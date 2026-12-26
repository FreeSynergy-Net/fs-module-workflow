//! The smallest runner, the good paths: one run, one connection per module for the call's principal, the records it leaves.

mod support;

use fs_workflow_runner::{ArgSource, RunState, StepOutcome};
use support::*;

#[test]
fn a_one_step_flow_runs_and_the_run_is_the_header_object() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step(
        "create",
        vec![("title", ArgSource::Input(param("title")))],
    )]);
    let report = r
        .run(
            &Call("person:a"),
            &p,
            &start(&[("title", "Buy milk")], false),
        )
        .expect("runs");
    assert_eq!(report.state, RunState::Done);
    assert_eq!(
        report.run.to_string(),
        "0193a5c0-7d3e-7000-8000-0000000000aa"
    );
}

#[test]
fn the_wire_opens_one_connection_per_module_for_the_principal_of_the_call() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(r.wire().seen().sent.borrow().len(), 2);
    assert_eq!(
        *r.wire().seen().connected.borrow(),
        [("tasks".to_owned(), "person:a".to_owned())]
    );
}

#[test]
fn the_initiator_of_the_header_is_the_principal_of_the_call_and_nothing_else() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    r.run(&Call("person:b"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(r.log().began.borrow()[0].initiator.canonical(), "person:b");
    assert_eq!(r.wire().seen().connected.borrow()[0].1, "person:b");
}

#[test]
fn a_connection_the_door_does_not_give_ends_the_run_with_its_code() {
    let line = Line::with(Shared {
        no_connection: true,
        ..Shared::default()
    });
    let r = runner(line, Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    let report = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect("a run exists");
    assert_eq!(report.state, RunState::Refused);
    assert_eq!(
        r.log().steps.borrow()[0].0.outcome,
        StepOutcome::NotSent("no-connection")
    );
    assert!(r.wire().seen().sent.borrow().is_empty());
}

#[test]
fn two_steps_run_in_order_and_each_leaves_its_record() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(*r.wire().seen().sent.borrow(), ["create", "link"]);
    let steps = r.log().steps.borrow();
    assert_eq!(
        steps
            .iter()
            .map(|(rec, st)| (rec.position, *st))
            .collect::<Vec<_>>(),
        [(1, RunState::Running), (2, RunState::Done)]
    );
}

#[test]
fn the_wire_is_told_the_run_as_the_reference_of_the_header_object() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(
        *r.wire().seen().runs.borrow(),
        ["urn:uuid:0193a5c0-7d3e-7000-8000-0000000000aa"]
    );
}
