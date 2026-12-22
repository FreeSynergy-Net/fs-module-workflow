//! The port a component starts a workflow through: tell the host "run this workflow with these arguments".
//!
//! Pattern: Port + Adapter – the real adapter is [`RunStarter`] plus the runner (slice 1c, on the new interface line); the
//! [`crate::FakeRunner`] stands for it. No async: the host runs it off the UI thread and the change feed brings the new state.

use crate::{RunInput, RunReport, Seat, StartRequest};

/// Runs a workflow and reports how it ended.
pub trait RunWorkflow {
    /// Run `request` as `by` with `input`. A seat the door refuses gets [`RunReport::Refused`] with the code `forbidden`; nothing
    /// runs then.
    fn run(&self, by: &Seat, request: &StartRequest, input: &RunInput) -> RunReport;
}
