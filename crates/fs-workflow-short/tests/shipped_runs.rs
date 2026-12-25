//! The nine shipped short TOML files run: each plan passes the plan check, a direct flow sends its command, a delete runs only after a yes.

use std::fs;
use std::path::Path;

use fs_workflow_run::Plan;
use fs_workflow_short::flow::Origin;
use fs_workflow_short::short_toml::read_flow;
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

const SHIPPED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../workflows");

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

fn from_toml(name: &str) -> Plan {
    let text = fs::read_to_string(Path::new(SHIPPED).join(format!("{name}.toml"))).expect("a file");
    read_flow(&text, Origin::Other)
        .unwrap_or_else(|why| panic!("{name}: {why}"))
        .plan
}
