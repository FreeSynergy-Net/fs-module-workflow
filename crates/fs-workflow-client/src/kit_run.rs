//! The conformance rows of a [`RunWorkflow`] that has a door: every implementor (the fake, the real adapter) runs them.
//!
//! Pattern: Conformance kit. The rows that need a scripted answer (a refusal with params, a waiting step) belong to the fake and
//! live in `tests/run_workflow.rs`; the real adapter runs them in the host kit with real steps.

use fs_kernel_types::CheckedName;

use crate::kit::permit;
use crate::{
    CommandWord, RunInput, RunReport, RunStarter, RunWorkflow, Seat, StartRequest, WorkflowName,
};

fn ask() -> StartRequest {
    let name = WorkflowName::parse("game.move.shown").expect("a workflow name");
    StartRequest::new(name, permit(&["records.read"], 5))
}

fn forbidden() -> RunReport {
    RunReport::Refused {
        code: CommandWord::parse("forbidden").expect("a word"),
        params: Vec::new(),
    }
}

/// An AI, a bot and a module seat get the refusal `forbidden` and nothing runs (the door says no; no step is tried).
///
/// # Panics
/// When the runner breaks the row.
pub fn a_seat_the_door_refuses_gets_forbidden(run: &dyn RunWorkflow) {
    for seat in [Seat::Ai, Seat::Bot, Seat::Module] {
        assert_eq!(
            run.run(&seat, &ask(), &RunInput::none()),
            forbidden(),
            "{seat:?}"
        );
    }
}

/// A person's run is not refused by the door.
///
/// # Panics
/// When the runner breaks the row.
pub fn a_person_is_not_refused_by_the_door(run: &dyn RunWorkflow) {
    assert_ne!(
        run.run(&Seat::Person, &ask(), &RunInput::none()),
        forbidden()
    );
}

/// `may_start` answers what `run` does: a control is locked exactly when the run would be refused by the door.
///
/// # Panics
/// When the runner breaks the row.
pub fn may_start_agrees_with_the_run<T: RunStarter + RunWorkflow>(both: &T) {
    for seat in [Seat::Person, Seat::Ai, Seat::Bot, Seat::Module] {
        let refused = both.run(&seat, &ask(), &RunInput::none()) == forbidden();
        assert_eq!(both.may_start(&seat, &ask()).is_err(), refused, "{seat:?}");
    }
}
