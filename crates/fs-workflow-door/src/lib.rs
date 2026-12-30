//! The real adapter of the workflow run port (workflow.run, slice 1c).
//!
//! Pattern: Adapter – [`DoorRunner`] implements [`fs_workflow_client::RunWorkflow`] over the door of `fs-rpc`
//! (`Ports::start_run`) and the plan runner of `fs-workflow-run`; the fake of the client crate implements the same port and the
//! same kit rows (`fs_workflow_client::kit_run`) hold both to it. The port is async without `Send` (the door's `Rc<Run>` is not).

mod bound;
mod code;
mod fingerprint;
mod links;
mod profile;
mod runner;
mod start_guard;
mod subject;

pub use bound::{OwnerTable, WordOwners, bound_word_of};
pub use code::code_of;
pub use links::{GuardedRunLinks, RunLinks};
pub use profile::profile_of;
pub use runner::DoorRunner;
pub use start_guard::{AiSeats, AllowList, Consents, StartAbout, StartGuards, Subjects};
pub use subject::{subject_checked, subject_of};
