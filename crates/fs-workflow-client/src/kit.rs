//! The conformance rows of a [`RunStarter`]: every implementor (the fake, the real adapter over the door) runs them.
//!
//! Pattern: Conformance kit. Each row takes a starter built for the row so the same rows hold for any implementation. Rows that need
//! the real host (secret-typed field text, a human step that waits, children spending the parent's remaining steps) are listed as
//! pending in `tests/pending.rs` with their reason.

use fs_kernel_types::CheckedName;

use crate::{
    CommandKey, HandleBook, Permit, Refused, RunStarter, Seat, StartRequest, WorkflowName,
};

/// A permit of the listed command keys.
///
/// # Panics
/// When a key has not the form of a command key (a mistake in a row).
#[must_use]
pub fn permit(commands: &[&str], steps: u32) -> Permit {
    Permit::new(
        commands
            .iter()
            .map(|c| CommandKey::parse(c).expect("a command key")),
        steps,
    )
}

fn ask(commands: &[&str], steps: u32) -> StartRequest {
    let name = WorkflowName::parse("object.clone.direct").expect("a workflow name");
    StartRequest::new(name, permit(commands, steps))
}

/// An AI seat cannot start a run (a bridge seat calls step commands one by one, without a run).
///
/// # Panics
/// When the starter breaks the row.
pub fn an_ai_seat_cannot_start(door: &dyn RunStarter) {
    assert!(matches!(
        door.start(&Seat::Ai, &ask(&["records.read"], 5)),
        Err(Refused::Forbidden(_))
    ));
}

/// A bot and a module seat cannot start a run either.
///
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
///
/// # Panics
/// When the starter breaks the row.
pub fn a_person_starts_a_first_run(door: &dyn RunStarter) {
    let link = door
        .start(&Seat::Person, &ask(&["records.read"], 3))
        .unwrap();
    assert_eq!(link.depth(), 1);
}

/// A workflow that names a WIDER profile than the starter's gains nothing: the link is within the starter's permit and the request.
///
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
    let vault = CommandKey::parse("vault.read").expect("a command key");
    assert!(!link.permit().lists(&vault));
}

/// A run starts a child only if its own permit lists `run.start`, and the child never exceeds the run above.
///
/// # Panics
/// When the starter breaks the row.
pub fn a_child_run_needs_the_start_command_and_stays_within_the_parent(door: &dyn RunStarter) {
    let silent = door
        .start(&Seat::Person, &ask(&["records.read"], 5))
        .unwrap();
    assert!(matches!(
        door.start(
            &Seat::InRun(silent.handle().clone()),
            &ask(&["records.read"], 5)
        ),
        Err(Refused::Forbidden(_))
    ));
    let parent = door
        .start(&Seat::Person, &ask(&["run.start", "records.read"], 2))
        .unwrap();
    let link = door
        .start(
            &Seat::InRun(parent.handle().clone()),
            &ask(&["run.start", "records.read", "records.delete"], 50),
        )
        .unwrap();
    assert!(
        link.permit().within(parent.permit()),
        "a child cannot exceed the run above"
    );
    assert_eq!(link.depth(), parent.depth() + 1);
}

/// A hand-built in-run seat gains nothing: a handle the caller made itself (from a book of its own, with any permit and depth) is
/// refused, because only the door's own book knows the runs it made.
///
/// # Panics
/// When the starter breaks the row.
pub fn a_forged_in_run_seat_is_refused(door: &dyn RunStarter) {
    let mine = HandleBook::new();
    let forged = mine.issue(
        permit(&["run.start", "vault.read", "records.delete"], 9_999),
        0,
    );
    let wide = ask(&["run.start", "vault.read"], 9_999);
    assert!(matches!(
        door.start(&Seat::InRun(forged.handle().clone()), &wide),
        Err(Refused::Forbidden(_))
    ));
}

/// A chain of runs: with the limit 3 the first three levels start, the fourth is refused `TooDeep` (the depth is the parent's plus one).
///
/// # Panics
/// When the starter breaks the row (the door must have the depth limit 3).
pub fn the_fourth_level_of_runs_is_refused(door: &dyn RunStarter) {
    let want = ask(&["run.start"], 9);
    let mut link = door.start(&Seat::Person, &want).unwrap();
    assert_eq!(link.depth(), 1);
    for level in 2..=3 {
        link = door
            .start(&Seat::InRun(link.handle().clone()), &want)
            .unwrap();
        assert_eq!(link.depth(), level);
    }
    assert_eq!(
        door.start(&Seat::InRun(link.handle().clone()), &want),
        Err(Refused::TooDeep)
    );
}
