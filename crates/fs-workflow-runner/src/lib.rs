//! The smallest run path of the workflow module (first proof): a sequence of `call` steps and nothing else.
//!
//! * A [`RunPlan`] is the workflow name, the digest of its plan and its [`CallStep`]s (a module word and its arguments).
//! * [`Runner::run`] checks the whole plan BEFORE the first step (inputs present, every word declared), writes the run header, then
//!   sends each step as one `Act` command over a [`Link`] the [`Wire`] opens once per module for the run's principal (the person of the
//!   verified call, from [`Origin`]); the stamp lives in that connection, made by the door for the host's own seat. The runner holds no
//!   rights, makes no stamp and passes none on: the door judges every step.
//! * The first refusal ends the run: its record says why, nothing after it is sent. The run is an object: its id is the header's.
//!
//! Not here (cards for the wave): switch, set, goto, waiting for a person, nested runs, budgets, guards, resume.
//!
//! Pattern: Interpreter over a closed plan, with Ports (wire, log, declarations) so every effect is a fake in a row.

mod columns;
mod command;
mod decision_check;
mod from_rows;
mod initiator;
mod plan;
mod ports;
mod record;
mod rows;
mod runner;

pub use columns::{ColumnRefused, SeatRefused, seat_from_column, source_from_columns};
pub use decision_check::{DecisionRefused, check_decisions};
pub use from_rows::{ReadRefused, plan_from_rows};
pub use initiator::{InitiatorKind, check_initiator};
pub use plan::{ArgSource, CallStep, MAX_STEPS, PlanDigest, PlanError, RunPlan};
pub use ports::{
    CommandDeclaration, CommandDeclarations, Link, LogRefused, Origin, RunLog, Wire, WireError,
};
pub use record::{RunHeader, RunState, StepOutcome, StepRecord};
pub use rows::{
    ArgumentRow, CaseRow, FlowRow, OutcomeKind, PlanRows, SourceRow, StepRow, TestKind, TestRow,
};
pub use runner::{RunReport, Runner, StartRefused};
