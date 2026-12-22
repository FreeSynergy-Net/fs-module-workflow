//! The port a component starts a workflow through: tell the host "run this workflow with these arguments".
//!
//! Pattern: Port + Adapter – the real adapter is [`RunStarter`] plus the runner (slice 1c, on the new interface line); the
//! [`crate::FakeRunner`] stands for it, and both run the same kit. The port is ASYNC with no `Send` bound (browser futures are
//! `!Send`, the door's `Rc<Run>` too); the crate has no runtime and no `block_on`: the host awaits it off the UI thread with the
//! executor it has, and the change feed brings the new state.
//!
//! WHO asks is never an argument: the seat is a fact the door stamped on the CONNECTION, so the adapter takes it from there (a
//! component cannot say "I am a person"). A run inside a run hands in only the door-made [`RunHandle`] it was given.

use crate::{Refused, RunHandle, RunInput, RunReport, StartRequest};

/// Runs a workflow and reports how it ended.
#[allow(async_fn_in_trait)] // no `Send` bound on purpose: see the module doc
pub trait RunWorkflow {
    /// Run `request` with `input`, as the seat of this connection; `within` is the run this one is started inside (a door-made
    /// handle), `None` for a first run. A refusal of the door is a [`RunReport::Refused`] with its own code (`forbidden`,
    /// `unknown-run`, `run-start-not-listed`, `too-deep`); nothing runs then.
    async fn run(
        &self,
        request: &StartRequest,
        input: &RunInput,
        within: Option<&RunHandle>,
    ) -> RunReport;

    /// Would the door start this run for this connection? A read-only question that creates no run; a component locks a control
    /// with it. The default refuses (fail closed).
    ///
    /// # Errors
    /// [`Refused`]: the refusal `run` would give.
    async fn may_run(
        &self,
        request: &StartRequest,
        within: Option<&RunHandle>,
    ) -> Result<(), Refused> {
        let _ = (request, within);
        Err(Refused::Forbidden("may-run-not-answered"))
    }
}
