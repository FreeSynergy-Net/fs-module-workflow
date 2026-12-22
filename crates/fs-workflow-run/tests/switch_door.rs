//! Slice 2b row M-b (A2/A3): a `switch` cannot route around the door. A field test only decides WHICH step runs next; the command of the
//! step it picks still goes through the caller's link, and when the door refuses it (a `human_only` command from a run, a missing
//! right) the run is refused there: the refusal is never skipped, the steps after it never run.

mod support;

use fs_workflow_run::{
    RESULT_FIELD_BYTES, RESULT_FIELDS, RESULT_RUN_BYTES, RunOutcome, TEST_TERMS,
};
use support::run_with;

const COUNTERS: [(&str, u64); 4] = [
    (RESULT_FIELDS, 4),
    (RESULT_FIELD_BYTES, 64),
    (RESULT_RUN_BYTES, 256),
    (TEST_TERMS, 2),
];

const FLOW: &str = "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - first:\n            when: '${ $context.one.n >= 3 }'\n            then: guarded\n  - guarded:\n      call: object.create:1.0.0@fs\n      then: end\n  - after:\n      call: act:1.0.0@rec\n      with:\n        mark: after\n";

/// Row `test.cannot-route-around-the-door`: the picked step's command reaches the link and its refusal ends the run.
#[test]
fn a_field_test_cannot_route_around_a_refusing_door() {
    // the first command that reaches the link is the guarded one; the door refuses it
    let ((outcome, seen), sent) = run_with(FLOW, &COUNTERS, 1);
    assert!(matches!(outcome, RunOutcome::Refused { .. }), "{outcome:?}");
    assert_eq!(sent, ["object.create"], "the door was asked, not skipped");
    assert!(
        seen.iter().all(|(path, _)| path != "mark"),
        "no step after the refused one ran: {seen:?}"
    );
}

/// The same flow with a door that allows it finishes, so the row above is the door's doing, not the flow's.
#[test]
fn the_same_flow_finishes_when_the_door_allows() {
    let ((outcome, _), sent) = run_with(FLOW, &COUNTERS, 0);
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    assert_eq!(sent, ["object.create"]);
}
