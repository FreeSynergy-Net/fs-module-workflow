//! The port: ask the door for a run link.
//!
//! Pattern: Port (Hexagonal) – Tell, don't ask: the caller says "start this workflow as this seat" and gets a link or a refusal.

use crate::{RunLink, Seat, StartRequest};

/// Why the door did not start a run (a code, never a text a person typed).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// The seat may not start a run (an AI, a bot, a module; a run whose permit does not list `run.start`).
    Forbidden(&'static str),
    /// Too deep in runs.
    TooDeep,
}

/// Starts a run through the door.
pub trait RunStarter {
    /// Start the workflow of `request` as `by`.
    ///
    /// # Errors
    /// [`Refused`]: the seat may not start a run, or the runs are too deep.
    fn start(&self, by: &Seat, request: &StartRequest) -> Result<RunLink, Refused>;
}
