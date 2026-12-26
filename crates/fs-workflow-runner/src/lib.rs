//! The smallest run path of the workflow module (first proof): a sequence of `call` steps and nothing else.
//!
//! * A [`RunPlan`] is the workflow name, the digest of its plan and its [`CallStep`]s (a module word and its arguments).
//! * [`Runner::run`] checks the whole plan BEFORE the first step (inputs present, every word declared), writes the run header, then
//!   sends each step as one `Act` command over the [`Wire`] with the stamp of the starter, carried as it is: the runner holds no
//!   rights and makes no stamp, the door judges every step.
//! * The first refusal ends the run: its record says why, nothing after it is sent. The run is an object: its id is the header's.
//!
//! Not here (cards for the wave): switch, set, goto, waiting for a person, nested runs, budgets, guards, resume.
//!
//! Pattern: Interpreter over a closed plan, with Ports (wire, log, declarations) so every effect is a fake in a row.

mod plan;
mod ports;
mod record;
mod runner;

pub use plan::{ArgSource, CallStep, MAX_STEPS, PlanDigest, PlanError, RunPlan};
pub use ports::{CommandDeclaration, CommandDeclarations, LogRefused, RunLog, Wire, WireError};
pub use record::{RunHeader, RunState, StepOutcome, StepRecord};
pub use runner::{RunReport, Runner, StartRefused};
