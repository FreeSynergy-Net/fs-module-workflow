//! Nested `do` bodies of a file become flat steps with ids that depend only on the names in the file.
//!
//! Pattern: Scenario test over `tests/fixtures/nested.yaml` (two levels, sibling references in `then` and in a `switch` test).

use fs_interfaces::object::{Budget, STEPS};
use fs_kernel_decision::Answer;
use fs_types::CheckedName;
use fs_workflow::{StepId, Workflow};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{FakeLink, NoSource, targets};
use fs_workflow_run::{Next, Plan, RunOutcome, Runner, TaskRegistry};

const NESTED: &str = include_str!("fixtures/nested.yaml");

fn flat(text: &str) -> Workflow {
    Walker
        .walk_flat(text, "nested.yaml")
        .expect("a workflow")
        .workflow
}

fn ids(workflow: &Workflow) -> Vec<String> {
    workflow
        .steps()
        .iter()
        .map(|s| s.id().as_str().to_owned())
        .collect()
}

fn id(text: &str) -> StepId {
    StepId::parse(text).expect("an id")
}

#[test]
fn nested_bodies_get_flat_ids_in_file_order() {
    assert_eq!(
        ids(&flat(NESTED)),
        [
            "ask",
            "route",
            "work",
            "work.prepare",
            "work.inner",
            "work.inner.check",
            "work.inner.finish",
            "work.ask",
            "work.gate",
        ]
    );
}

#[test]
fn the_same_file_gives_the_same_ids_every_time() {
    assert_eq!(ids(&flat(NESTED)), ids(&flat(NESTED)));
    assert_eq!(flat(NESTED), flat(NESTED));
}

#[test]
fn an_unrelated_step_does_not_change_an_id() {
    let before = ids(&flat(NESTED));
    let extra = "  - extra:\n      call: object.update:0.0.1@fs\n";
    let after = ids(&flat(&format!("{NESTED}{extra}")));
    assert_eq!(
        after[..before.len()],
        before[..],
        "ids of an added step AFTER"
    );
    assert_eq!(after.last().map(String::as_str), Some("extra"));
    let first = NESTED.replacen(
        "do:\n",
        "do:\n  - lead:\n      call: object.update:0.0.1@fs\n",
        1,
    );
    let shifted = ids(&flat(&first));
    assert_eq!(shifted[1..], before[..], "ids of a step added BEFORE");
}

#[test]
fn the_plan_reads_flat_bodies_and_sibling_references() {
    let plan = Plan::read(&flat(NESTED)).expect("a plan");
    let work = plan.get(&id("work")).expect("work");
    let body: Vec<_> = work.body.iter().map(ToString::to_string).collect();
    assert_eq!(
        body,
        ["work.prepare", "work.inner", "work.ask", "work.gate"]
    );
    let gate = plan.get(&id("work.gate")).expect("work.gate");
    assert_eq!(gate.cases[0].of, id("work.ask"));
    assert_eq!(gate.cases[0].on, Answer::Yes);
    assert_eq!(gate.cases[0].then, Next::Goto(id("work.prepare")));
    let outer = plan.get(&id("route")).expect("route");
    assert_eq!(
        outer.cases[0].of,
        id("ask"),
        "an outer test is left as written"
    );
    assert_eq!(outer.cases[0].then, Next::Goto(id("work")));
}

#[test]
fn a_flat_workflow_runs_through_its_nested_bodies() {
    let text = NESTED.replace("@operator", "@yes");
    let plan = Plan::read(&flat(&text)).expect("a plan");
    let registry = TaskRegistry::standard();
    let targets = targets();
    let link = FakeLink::default();
    let report = block_on(
        Runner::new(
            &registry,
            &targets,
            &link,
            &NoSource,
            Budget::of([(STEPS, 20)]),
        )
        .run_plan(&plan),
    );
    assert!(
        matches!(report.outcome, RunOutcome::Finished),
        "{:?}",
        report.outcome
    );
    assert_eq!(
        *link.sent.borrow(),
        ["object.update", "object.update", "object.delete"]
    );
}
