//! The kit rows over the standard registry, plus the step budget and the foreign step.

use fs_kernel_interfaces::object::{Budget, STEPS};
use fs_kernel_types::CheckedName;
use fs_workflow::Next;
use fs_workflow::{Plan, TaskStep};
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{FakeLink, NoSource, call, id, targets};
use fs_workflow_run::kit::*;
use fs_workflow_run::{CallTask, DoTask, RunOutcome, Runner, SwitchTask, TaskRegistry};

#[test]
fn keys_are_standard() {
    task_key_is_standard(&CallTask);
    task_key_is_standard(&DoTask);
    task_key_is_standard(&SwitchTask);
    every_standard_key_has_object(&TaskRegistry::standard());
}

#[test]
fn rows_hold() {
    let registry = TaskRegistry::standard();
    registry_fails_closed(&registry);
    run_holds_no_rights(&registry);
    open_is_never_yes(&registry);
    call_refusal_stops_run(&registry);
    switch_routes_by_answer(&registry);
    do_runs_in_order(&registry);
    decision_needs_switch(&registry);
}

#[test]
fn a_loop_stops_at_the_step_budget() {
    let registry = TaskRegistry::standard();
    let link = FakeLink::default();
    let steps = vec![
        TaskStep::call(id("a"), call("object.create:1.0.0@fs"), vec![]).then(Next::Goto(id("a"))),
    ];
    let plan = Plan::new(fs_kernel_types::WorkflowName::parse("loop").unwrap(), steps);
    let targets = targets();
    let report = block_on(
        Runner::new(
            &registry,
            &targets,
            &link,
            &NoSource,
            Budget::of([(STEPS, 5)]),
        )
        .run_plan(&plan),
    );
    assert!(matches!(report.outcome, RunOutcome::Refused { .. }));
    assert_eq!(link.sent.borrow().len(), 5);
}

#[test]
fn no_budget_allows_nothing() {
    let registry = TaskRegistry::standard();
    let link = FakeLink::default();
    let plan = Plan::new(
        fs_kernel_types::WorkflowName::parse("none").unwrap(),
        vec![TaskStep::call(id("a"), call("o.c:1.0.0@fs"), vec![])],
    );
    let targets = targets();
    let report = block_on(
        Runner::new(&registry, &targets, &link, &NoSource, Budget::default()).run_plan(&plan),
    );
    assert!(matches!(report.outcome, RunOutcome::Refused { .. }));
    assert!(link.sent.borrow().is_empty());
}
