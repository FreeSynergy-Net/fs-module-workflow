//! The client side of starting a workflow run (workflow.run, first slice).
//!
//! Pattern: Port + Adapter – [`RunStarter`] is the port the runner uses to get a run link from the door (`run.start`); the real
//! adapter over the door comes on the new interface line, the [`FakeDoor`] stands for it in tests. The rows in [`kit`] are the
//! conformance kit: EVERY implementor of the port runs them (CLAUDE.md 7a.14).
//!
//! There is no module command `workflow.run`: the runner runs in the caller's process over the link the door made. The profile a
//! workflow asks for is only a REQUEST; what the link may do is the meet of it and the starter's permit.

mod fake;
mod fake_runner;
mod handle;
mod input;
pub mod kit;
pub mod kit_run;
mod link;
mod permit;
mod port;
mod report;
mod request;
mod runner;
mod seat;
mod start_map;

pub use fake::{FakeDoor, ProfileName};
pub use fake_runner::{FakeRunner, Scripted};
pub use fs_kernel_types::CommandWord;
pub use handle::{HandleBook, RunHandle};
pub use input::{FieldValue, RunInput, RunTarget};
pub use link::RunLink;
pub use permit::{CommandKey, Permit};
pub use port::{Refused, RunStarter};
pub use report::RunReport;
pub use request::{StartRequest, WorkflowName};
pub use runner::RunWorkflow;
pub use seat::Seat;
pub use start_map::{Shown, request_of, shown_of};
