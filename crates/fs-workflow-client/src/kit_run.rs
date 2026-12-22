//! The conformance rows of a [`RunWorkflow`] that has a door: every implementor (the fake, the real adapter) runs them.
//!
//! Pattern: Conformance kit. A row takes a MAKER of runners (`seat -> runner`): the seat of a connection is a fact the door
//! stamps, so a row builds one runner per seat and never passes a seat to `run`. The rows that need a scripted answer (a refusal
//! with params, a waiting step) belong to the fake and live in `tests/run_workflow.rs`.

use fs_kernel_types::CheckedName;

use crate::kit::permit;

use crate::{CommandWord, RunInput, RunReport, RunWorkflow, Seat, StartRequest, WorkflowName};

fn ask() -> StartRequest {
    StartRequest::new(WorkflowName::parse("object.update.direct").expect("a workflow name"))
}

fn refused_with(report: &RunReport, code: &str) -> bool {
    CommandWord::parse(code)
        .is_ok_and(|want| matches!(report, RunReport::Refused { code: c, .. } if *c == want))
}

/// A connection the door stamped as an AI, a bot or a module gets the refusal `forbidden` and nothing runs.
///
/// # Panics
/// When the runner breaks the row.
pub async fn a_seat_the_door_refuses_gets_forbidden<R: RunWorkflow>(make: impl Fn(Seat) -> R) {
    for seat in [Seat::Ai, Seat::Bot, Seat::Module] {
        let report = make(seat.clone())
            .run(&ask(), &RunInput::none(), None)
            .await;
        assert!(refused_with(&report, "forbidden"), "{seat:?}: {report:?}");
    }
}

/// A person's connection is not refused by the door.
///
/// # Panics
/// When the runner breaks the row.
pub async fn a_person_is_not_refused_by_the_door<R: RunWorkflow>(make: impl Fn(Seat) -> R) {
    let report = make(Seat::Person)
        .run(&ask(), &RunInput::none(), None)
        .await;
    assert!(!matches!(report, RunReport::Refused { .. }), "{report:?}");
}

/// `may_run` answers what `run` does: a control is locked exactly when the run would be refused by the door.
///
/// # Panics
/// When the runner breaks the row.
pub async fn may_run_agrees_with_the_run<R: RunWorkflow>(make: impl Fn(Seat) -> R) {
    for seat in [Seat::Person, Seat::Ai, Seat::Bot, Seat::Module] {
        let runner = make(seat.clone());
        let refused = matches!(
            runner.run(&ask(), &RunInput::none(), None).await,
            RunReport::Refused { .. }
        );
        assert_eq!(
            runner.may_run(&ask(), None).await.is_err(),
            refused,
            "{seat:?}"
        );
    }
}

/// A handle the caller made itself is refused with its OWN code `unknown-run` (not collapsed into `forbidden`), and the question
/// `may_run` agrees.
///
/// # Panics
/// When the runner breaks the row.
pub async fn a_forged_handle_is_refused_as_unknown_run<R: RunWorkflow>(make: impl Fn(Seat) -> R) {
    let mine = crate::HandleBook::new();
    let forged = mine.issue(permit(&["run.start", "records.read"], 9_999), 0);
    let runner = make(Seat::Person);
    let report = runner
        .run(&ask(), &RunInput::none(), Some(forged.handle()))
        .await;
    assert!(refused_with(&report, "unknown-run"), "{report:?}");
    assert!(runner.may_run(&ask(), Some(forged.handle())).await.is_err());
}
