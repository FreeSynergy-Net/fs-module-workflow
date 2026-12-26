//! The handler of the four seat-only words the package host pushes at the workflow host: `workflow.install`, `workflow.commit`,
//! `workflow.uninstall` and `workflow.sync`.
//!
//! Order of a call (fail closed, the first refusal ends it):
//! 1. the [`Seat`] judges the verified call: only the package host's exact seat passes, everything else is `not-your-seat`;
//! 2. the command is read (an act on a word of the module `workflow`, its parameters typed);
//! 3. the [`ProgramTable`](fs_workflow_programs::ProgramTable) applies it whole or not at all; its answer is `accepted` or a refusal code.
//!
//! Pattern: Chain of Responsibility over ports (seat, clock); the handler holds one table behind one lock and no rights of its own.

mod answer;
mod handler;
mod ports;
mod read;

pub use handler::ProgramsHandler;
pub use ports::{Clock, Seat};
