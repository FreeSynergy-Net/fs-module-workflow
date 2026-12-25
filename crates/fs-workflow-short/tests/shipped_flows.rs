//! The nine shipped flows of the module are short TOML files (`workflows/*.toml`, profile `data`). Rows of the conversion (card WV-4):
//! for each flow, the plan read from the committed TOML equals the plan the Serverless Workflow importer reads from the YAML it was
//! converted from (kept below `tests/fixtures/serverless-workflow/` as foreign-standard sample input, byte for byte the last shipped
//! text): the same steps, the same binding (`kind = "Object"`, its `word`, no program, no variant), the same canonical digest. The file
//! carries the version the YAML said, its title is the one the YAML wrote (`workflow.title.<name>`, the name the short form derives it
//! from), and it is the writer's own output (writing the flow read from it gives the same bytes). The second half runs the TOML plans: each passes the
//! plan check, a direct flow sends its command, a delete runs only after a yes.

use std::fs;
use std::path::Path;

use fs_workflow::Shown;
use fs_workflow_import_swf::Walker;
use fs_workflow_run::{Plan, WorkflowDigest, shipped_from_dir};
use fs_workflow_short::flow::{Flow, Origin};
use fs_workflow_short::short_toml::read_flow;
use fs_workflow_short::short_write::{Profile, write_flow};

const SHIPPED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../workflows");
const FOREIGN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/serverless-workflow"
);

/// The nine flows and the word each is bound on.
const NINE: [(&str, &str); 9] = [
    ("object.archive.direct", "archive"),
    ("object.clone.direct", "clone"),
    ("object.create.direct", "create"),
    ("object.delete.confirmed", "delete"),
    ("object.link.direct", "link"),
    ("object.restore.direct", "restore"),
    ("object.unarchive.direct", "unarchive"),
    ("object.unlink.direct", "unlink"),
    ("object.update.direct", "update"),
];

fn shipped_text(name: &str) -> String {
    fs::read_to_string(Path::new(SHIPPED).join(format!("{name}.toml"))).expect("a shipped file")
}

fn toml_flow(name: &str) -> Flow {
    read_flow(&shipped_text(name), Origin::Other).unwrap_or_else(|why| panic!("{name}: {why}"))
}

fn from_toml(name: &str) -> Plan {
    toml_flow(name).plan
}

fn yaml_workflow(name: &str) -> fs_workflow::Workflow {
    let text =
        fs::read_to_string(Path::new(FOREIGN).join(format!("{name}.yaml"))).expect("a fixture");
    Walker.walk(&text, name).expect("a workflow").workflow
}

fn from_yaml(name: &str) -> Plan {
    Plan::read(&yaml_workflow(name)).unwrap_or_else(|why| panic!("{name}: {why:?}"))
}

/// The flow the YAML gives: its plan and the version the shipped reader takes from it.
fn yaml_flow(name: &str) -> Flow {
    let layers = shipped_from_dir(Path::new(FOREIGN), None)
        .expect("the fixtures")
        .layers;
    let layer = layers
        .into_iter()
        .find(|layer| layer.workflow.name().to_string() == name)
        .expect("a layer");
    Flow {
        plan: from_yaml(name),
        version: layer.version,
    }
}

#[test]
fn the_package_ships_exactly_the_nine_flows_as_toml_and_no_yaml() {
    let mut names: Vec<String> = fs::read_dir(SHIPPED)
        .expect("the folder")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let expected: Vec<String> = NINE
        .iter()
        .map(|(name, _)| format!("{name}.toml"))
        .collect();
    assert_eq!(names, expected);
}

#[test]
fn each_toml_plan_equals_the_plan_the_importer_reads_from_its_yaml() {
    for (name, _) in NINE {
        assert_eq!(from_toml(name), from_yaml(name), "{name}");
    }
}

#[test]
fn each_is_bound_on_object_with_its_word_and_no_program_or_variant() {
    for (name, word) in NINE {
        let toml = from_toml(name).binding;
        assert_eq!(toml, from_yaml(name).binding, "{name}");
        assert_eq!(toml.kind.as_deref(), Some("Object"), "{name}");
        assert_eq!(toml.word.as_deref(), Some(word), "{name}");
        assert_eq!(toml.program, None, "{name}");
        assert_eq!(toml.variant, None, "{name}");
    }
}

#[test]
fn each_has_the_same_canonical_digest_from_both_readers() {
    for (name, _) in NINE {
        let toml = WorkflowDigest::of(&from_toml(name)).expect("a digest");
        let yaml = WorkflowDigest::of(&from_yaml(name)).expect("a digest");
        assert_eq!(toml, yaml, "{name}");
    }
}

#[test]
fn each_carries_the_version_the_yaml_said() {
    for (name, _) in NINE {
        let version = toml_flow(name).version;
        assert!(version.is_some(), "{name}");
        assert_eq!(version, yaml_flow(name).version, "{name}");
    }
}

#[test]
fn each_yaml_title_is_the_name_the_short_form_derives_it_from() {
    for (name, _) in NINE {
        let derived = format!("workflow.title.{name}");
        let title = yaml_workflow(name).title;
        assert!(matches!(title, Shown::Imported(_)), "{name}");
        assert_eq!(title.text(), derived, "{name}");
    }
}

#[test]
fn each_file_is_the_writer_s_own_output_of_the_imported_flow() {
    for (name, _) in NINE {
        let text = shipped_text(name);
        let again = write_flow(&toml_flow(name), Profile::Data, &[]).expect("written");
        assert_eq!(again, text, "{name}: not byte-stable");
        let converted = write_flow(&yaml_flow(name), Profile::Data, &[]).expect("written");
        assert_eq!(converted, text, "{name}: not the converted text");
    }
}

/// The TOML plans run: the plan check, the command a direct flow sends, the answer a delete waits for.
mod run {
    use std::cell::RefCell;

    use fs_kernel_interfaces::module::{
        Applied, CommandFacts, Declaration, Page, PageQuery, Refusal, kinds,
    };
    use fs_kernel_interfaces::object::{
        Budget, Command, CommandKey, Dispatch, KindName, Node, Reply, STEPS, TreeAsk,
    };
    use fs_kernel_types::CheckedName as _;
    use fs_workflow_run::kit::exec::block_on;
    use fs_workflow_run::kit::fake::{AskTarget, NoSource, id};
    use fs_workflow_run::{
        Answer, CallTarget, CallTargets, CommandTarget, OperatorTarget, RunOutcome, Runner, Sort,
        TaskRegistry, UnknownTask, namespaces,
    };

    use super::{NINE, from_toml};

    #[derive(Default)]
    struct Recording(RefCell<Vec<String>>);

    impl Dispatch for Recording {
        fn send(&self, command: Command) -> Reply<'_, Applied> {
            self.0.borrow_mut().push(command.what.command);
            Box::pin(async { Ok(Applied::default()) })
        }
        fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
            Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "page")) })
        }
        fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
            Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "tree")) })
        }
    }

    /// The targets of every namespace of the flows; the operator answers `answer`.
    fn targets(answer: Answer) -> CallTargets {
        let fact = |word: &str, activity: &str| {
            CommandFacts::new(
                CommandKey::parse(&format!("workflow.{word}")).expect("a key"),
                KindName::parse("Workflow").expect("a kind"),
                activity,
            )
        };
        let declaration = || {
            Declaration::of(vec![
                fact("create", "Create"),
                fact("update", "Update"),
                fact("delete", "Delete"),
                fact("restore", "Add"),
                fact("clone", "Create"),
                fact("link", "Add"),
                fact("unlink", "Remove"),
                fact("archive", "Update"),
                fact("unarchive", "Update"),
            ])
            .expect("a declaration")
        };
        let mut targets = CallTargets::new();
        for namespace in namespaces() {
            let target: Box<dyn CallTarget> = match namespace.sort {
                Sort::Command => Box::new(
                    CommandTarget::new(namespace.key, declaration()).for_subject("workflow"),
                ),
                Sort::Operator => Box::new(OperatorTarget::new(
                    namespace.key,
                    Box::new(AskTarget(answer)),
                )),
            };
            targets.register(target).expect("distinct");
        }
        targets
    }

    fn run(name: &str, answer: Answer) -> (RunOutcome, Vec<String>) {
        let (tasks, targets, link) = (
            TaskRegistry::standard(),
            targets(answer),
            Recording::default(),
        );
        let runner = Runner::new(
            &tasks,
            &targets,
            &link,
            &NoSource,
            Budget::of([(STEPS, 10)]),
        );
        let report = block_on(runner.run_plan(&from_toml(name)));
        (report.outcome, link.0.take())
    }

    #[test]
    fn each_passes_the_plan_check_with_only_call_and_switch() {
        for (name, _) in NINE {
            let plan = from_toml(name);
            for step in &plan.steps {
                assert!(
                    matches!(step.key.as_str(), "call" | "switch"),
                    "{name}: {}",
                    step.key
                );
            }
            TaskRegistry::standard()
                .check(&plan, &targets(Answer::Yes))
                .unwrap_or_else(|why| panic!("{name}: {why:?}"));
        }
    }

    #[test]
    fn a_delete_without_its_switch_is_refused_by_the_check() {
        let mut plan = from_toml("object.delete.confirmed");
        plan.steps.retain(|step| step.id != id("route"));
        assert!(matches!(
            TaskRegistry::standard().check(&plan, &targets(Answer::Yes)),
            Err(UnknownTask::DecisionNotSwitched { .. })
        ));
    }

    #[test]
    fn the_direct_flows_send_their_command() {
        for (name, word) in NINE {
            if name == "object.delete.confirmed" {
                continue;
            }
            let (outcome, sent) = run(name, Answer::Yes);
            assert!(matches!(outcome, RunOutcome::Finished), "{name}");
            assert_eq!(sent, [format!("workflow.{word}")], "{name}");
        }
    }

    #[test]
    fn a_delete_runs_only_after_a_yes() {
        let (outcome, sent) = run("object.delete.confirmed", Answer::Yes);
        assert!(matches!(outcome, RunOutcome::Finished));
        assert_eq!(sent, ["workflow.delete"]);
        let (outcome, sent) = run("object.delete.confirmed", Answer::No);
        assert!(matches!(outcome, RunOutcome::Finished));
        assert!(sent.is_empty(), "a no deleted: {sent:?}");
        let (outcome, sent) = run("object.delete.confirmed", Answer::Open);
        assert!(matches!(outcome, RunOutcome::Waiting(_)));
        assert!(sent.is_empty(), "an open deleted: {sent:?}");
    }
}
