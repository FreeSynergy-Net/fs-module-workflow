//! The starter of the Act path: ANY workflow, by its name, from the rows the host serves, run by the smallest runner.
//!
//! The act handler (`fs-workflow-act-handler`) has judged the call, read the command and checked the declared inputs; it hands a verified
//! call and an [`ActStart`] to a [`Starter`]. This is that starter, once for every workflow: it asks the rows port for the rows of the named
//! workflow, reads them into a plan (`plan_from_rows`: anything the smallest runner does not run is refused by name, never run as something
//! smaller), and runs the plan over the runner's three ports. There is no word, module or workflow name in this crate.
//!
//! The answer is the run, as an object: its id. A run whose step was refused still has an id; its state and records say what happened.
//!
//! Pattern: Adapter (rows port + runner as the `Starter` of the handler).

mod parts;
mod rows;
mod starter;
mod view;

pub use parts::{PartRow, PartTables, rows_from_parts};
pub use rows::{RowsUnreadable, WorkflowRows};
pub use starter::RunStarter;
pub use view::{RunData, RunRow, StepLine, StepResult, run_rows};
