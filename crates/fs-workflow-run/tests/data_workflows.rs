//! The four action workflows are DATA files of the module (`workflows/`), bound on `Object`; they read, check and run.

use std::cell::RefCell;
use std::fs;
use std::path::Path;

use fs_kernel_interfaces::module::{
    Applied, CommandFacts, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_kernel_interfaces::object::{
    Budget, Command, CommandKey, Dispatch, KindName, Node, Reply, STEPS, TreeAsk,
};
use fs_kernel_types::CheckedName;
use fs_workflow::Workflow;
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{AskTarget, NoSource, id};
use fs_workflow_run::{
    ActionBinding, Answer, CallTarget, CallTargets, CommandTarget, OperatorTarget, RunOutcome,
    Runner, Sort, TaskRegistry, UnknownTask, namespaces, read_plan,
};

const WORKFLOWS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../workflows");
const FOUR: [(&str, &str); 4] = [
    ("object.create.direct", "create"),
    ("object.update.direct", "update"),
    ("object.delete.confirmed", "delete"),
    ("object.restore.direct", "restore"),
];
/// The five shared words of the second wave (CUT-object-layer section 15), all direct.
const SECOND_WAVE: [(&str, &str); 5] = [
    ("object.clone.direct", "clone"),
    ("object.link.direct", "link"),
    ("object.unlink.direct", "unlink"),
    ("object.archive.direct", "archive"),
    ("object.unarchive.direct", "unarchive"),
];

fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    FOUR.into_iter().chain(SECOND_WAVE)
}

fn load(name: &str) -> Workflow {
    let text =
        fs::read_to_string(Path::new(WORKFLOWS).join(format!("{name}.yaml"))).expect("a file");
    Walker.walk(&text, name).expect("a workflow").workflow
}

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

/// The targets of every namespace of the data file; the operator answers `answer`.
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
            Sort::Command => {
                Box::new(CommandTarget::new(namespace.key, declaration()).for_subject("workflow"))
            }
            Sort::Operator => Box::new(OperatorTarget::new(
                namespace.key,
                Box::new(AskTarget(answer)),
            )),
        };
        targets.register(target).expect("distinct");
    }
    targets
}

#[test]
fn each_is_bound_on_object_with_its_word() {
    for (name, word) in all() {
        let binding = ActionBinding::read(&load(name)).expect("a binding");
        assert_eq!(binding.kind.as_str(), "Object", "{name}");
        assert_eq!(binding.word.as_str(), word, "{name}");
        assert_eq!(binding.workflow.as_str(), name);
    }
}

#[test]
fn each_passes_the_plan_check_with_only_the_three_task_keys() {
    for (name, _) in all() {
        let plan = read_plan(&load(name)).expect("a plan");
        for step in &plan.steps {
            assert!(
                matches!(step.key.as_str(), "call" | "do" | "switch"),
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
    let mut plan = read_plan(&load("object.delete.confirmed")).expect("a plan");
    plan.steps.retain(|s| s.id != id("route"));
    assert!(matches!(
        TaskRegistry::standard().check(&plan, &targets(Answer::Yes)),
        Err(UnknownTask::DecisionNotSwitched { .. })
    ));
}

fn run(name: &str, answer: Answer) -> (RunOutcome, Vec<String>) {
    let (tasks, targets, link) = (
        TaskRegistry::standard(),
        targets(answer),
        Recording::default(),
    );
    let budget = Budget::of([(STEPS, 10)]);
    let runner = Runner::new(&tasks, &targets, &link, &NoSource, budget);
    let report = block_on(runner.run_plan(&read_plan(&load(name)).expect("a plan")));
    (report.outcome, link.0.take())
}

#[test]
fn the_direct_workflows_send_their_command() {
    for (name, word) in [FOUR[0], FOUR[1], FOUR[3]].into_iter().chain(SECOND_WAVE) {
        let (outcome, sent) = run(name, Answer::Yes);
        assert!(matches!(outcome, RunOutcome::Finished), "{name}");
        assert_eq!(sent, [format!("workflow.{word}")]);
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
