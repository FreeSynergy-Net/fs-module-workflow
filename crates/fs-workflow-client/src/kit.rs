//! The conformance rows of a [`RunStarter`]: every implementor (the fake, the real adapter over the door) runs them.
//!
//! Pattern: Conformance kit. Each row takes a starter built as `door(starter_permit, depth_limit)` so the same rows hold for any
//! implementation. Rows that need the real host (secret-typed field text, a human step that waits) are listed as pending in
//! `tests/pending.rs` with their reason.

use crate::{Permit, Refused, RunStarter, Seat, StartRequest, WorkflowName};

fn ask(commands: &[&str], steps: u32) -> StartRequest {
    StartRequest::new(
        WorkflowName::new("object.clone.direct"),
        Permit::new(commands, steps),
    )
}

/// An AI seat cannot start a run (a bridge seat calls step commands one by one, without a run).
/// # Panics
/// When the starter breaks the row.
pub fn an_ai_seat_cannot_start(door: &dyn RunStarter) {
    assert!(matches!(
        door.start(&Seat::Ai, &ask(&["records.read"], 5)),
        Err(Refused::Forbidden(_))
    ));
}

/// A bot and a module seat cannot start a run either.
/// # Panics
/// When the starter breaks the row.
pub fn a_bot_and_a_module_cannot_start(door: &dyn RunStarter) {
    for seat in [Seat::Bot, Seat::Module] {
        assert!(matches!(
            door.start(&seat, &ask(&["records.read"], 5)),
            Err(Refused::Forbidden(_))
        ));
    }
}

/// A person starts a first run (depth 1).
/// # Panics
/// When the starter breaks the row.
pub fn a_person_starts_a_first_run(door: &dyn RunStarter) {
    let link = door
        .start(&Seat::Person, &ask(&["records.read"], 3))
        .unwrap();
    assert_eq!(link.depth(), 1);
}

/// A workflow that names a WIDER profile than the starter's gains nothing: the link is within the starter's permit and the request.
/// # Panics
/// When the starter breaks the row.
pub fn a_wider_request_gains_nothing(door: &dyn RunStarter, starter: &Permit) {
    let wide = ask(&["records.read", "vault.read", "records.delete"], 9_999);
    let link = door.start(&Seat::Person, &wide).unwrap();
    assert!(
        link.permit().within(starter),
        "the link is within the starter's permit"
    );
    assert!(link.permit().within(wide.asked()));
    assert!(!link.permit().lists(&crate::Command::new("vault.read")));
}

/// A run starts a child only if its own permit lists `run.start`, and the child never exceeds the run above.
/// # Panics
/// When the starter breaks the row.
pub fn a_child_run_needs_the_start_command_and_stays_within_the_parent(door: &dyn RunStarter) {
    let silent = Seat::InRun(Permit::new(&["records.read"], 5));
    assert!(matches!(
        door.start(&silent, &ask(&["records.read"], 5)),
        Err(Refused::Forbidden(_))
    ));
    let parent = Permit::new(&["run.start", "records.read"], 2);
    let link = door
        .start(
            &Seat::InRun(parent.clone()),
            &ask(&["run.start", "records.read", "records.delete"], 50),
        )
        .unwrap();
    assert!(
        link.permit().within(&parent),
        "a child cannot exceed the run above"
    );
    assert_eq!(link.depth(), 2);
}

/// Runs deeper than the limit are refused.
/// # Panics
/// When the starter breaks the row.
pub fn runs_too_deep_are_refused(door: &dyn RunStarter) {
    let parent = Seat::InRun(Permit::new(&["run.start"], 5));
    assert_eq!(
        door.start(&parent, &ask(&["run.start"], 5)),
        Err(Refused::TooDeep)
    );
}
