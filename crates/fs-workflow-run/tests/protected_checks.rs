//! The protected checks: a flow calls a check of the tool by a fixed name (`<name>:1@check`), the namespace is reserved, an unknown name is
//! refused at the plan check (import) and at the run, and a `No` of a check stops the run.
//!
//! Pattern: Conformance rows – one test per rule, over a fake port of checks.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

mod protected_support;

use fs_kernel_interfaces::object::{Budget, STEPS};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{FakeLink, NoSource};
use fs_workflow_run::{
    CallTargets, CheckTarget, Plan, RunOutcome, Runner, TaskRegistry, UnknownTask,
};
use protected_support::{Fake, Rec, SIGNED, Squatter, plan, required, targets};

#[test]
fn an_unknown_check_is_refused_at_the_plan_check() {
    let noted = Arc::default();
    let targets = targets(&noted);
    let flow = plan(None, "  - one:\n      call: no-such-check:1@check\n");
    let found = TaskRegistry::standard().check(&flow, &targets);
    assert!(matches!(found, Err(UnknownTask::NoCheck { ref name, .. }) if name == "no-such-check"));
    // without any target of the namespace no name exists at all
    let none = CallTargets::new();
    assert!(matches!(
        TaskRegistry::standard().check(&plan(None, SIGNED), &none),
        Err(UnknownTask::NoTarget { .. } | UnknownTask::NoCheck { .. })
    ));
    assert!(
        TaskRegistry::standard()
            .check(&plan(None, SIGNED), &targets)
            .is_ok()
    );
}

#[test]
fn an_unknown_check_is_refused_at_the_run_and_nothing_runs() {
    let noted = Arc::default();
    let targets = targets(&noted);
    let registry = TaskRegistry::standard().with_required(required());
    let flow = plan(
        Some("library"),
        "  - sig:\n      call: verify-signature:1@check\n  - one:\n      call: no-such-check:1@check\n",
    );
    let link = FakeLink::default();
    let runner = Runner::new(
        &registry,
        &targets,
        &link,
        &NoSource,
        Budget::of(vec![(STEPS, 10)]),
    );
    let report = block_on(runner.run_plan(&flow));
    assert!(matches!(report.outcome, RunOutcome::Refused { .. }));
    assert!(noted.lock().unwrap().is_empty(), "no check ran");
}

#[test]
fn a_no_of_a_check_stops_the_run_and_the_next_step_never_runs() {
    let noted = Arc::default();
    let mut targets = targets(&noted);
    let rec = Rec(RefCell::new(0));
    // keep a handle: the target is boxed, so count through a second plain target
    targets.register(Box::new(rec)).expect("rec");
    let registry = TaskRegistry::standard();
    let flow = plan(
        None,
        "  - row:\n      call: verify-row:1@check\n      with:\n        row: bad\n  - after:\n      call: act:1@rec\n",
    );
    let link = FakeLink::default();
    let runner = Runner::new(
        &registry,
        &targets,
        &link,
        &NoSource,
        Budget::of(vec![(STEPS, 10)]),
    );
    let report = block_on(runner.run_plan(&flow));
    assert!(
        matches!(report.outcome, RunOutcome::Refused { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(noted.lock().unwrap().as_slice(), ["verify-row"]);
    assert!(
        !report
            .trace
            .iter()
            .any(|t| format!("{t:?}").contains("after")),
        "the next step ran"
    );
}

#[test]
fn only_the_check_target_holds_the_namespace_check() {
    let mut targets = CallTargets::new();
    assert!(targets.register(Box::new(Squatter)).is_err());
    let noted: Arc<Mutex<Vec<String>>> = Arc::default();
    assert!(
        targets
            .register(Box::new(CheckTarget::new(Box::new(Fake(noted)))))
            .is_ok()
    );
    // a second target of the namespace is a taken key
    let again: Arc<Mutex<Vec<String>>> = Arc::default();
    assert!(
        targets
            .register(Box::new(CheckTarget::new(Box::new(Fake(again)))))
            .is_err()
    );
}

#[test]
fn the_kind_key_is_read_exactly_and_is_not_part_of_the_digest() {
    let with = plan(Some("library"), SIGNED);
    let without = plan(None, SIGNED);
    assert_eq!(with.flow.as_deref(), Some("library"));
    assert_eq!(with.canonical().unwrap(), without.canonical().unwrap());
    for bad in ["freesynergy.net:Flow: library", "freesynergy.net:flow: 7"] {
        let text = format!(
            "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: flow\n  version: 0.0.1\n  metadata:\n    {bad}\ndo:\n  - one:\n      call: act:1@rec\n"
        );
        let workflow = Walker.walk(&text, "flow.yaml").unwrap().workflow;
        assert!(
            matches!(Plan::read(&workflow), Err(UnknownTask::BadBinding { .. })),
            "{bad}"
        );
    }
}
