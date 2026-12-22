//! The client side of starting a workflow run (workflow.run, first slice).
//!
//! Pattern: Port + Adapter – [`RunStarter`] is the port the runner uses to get a run link from the door (`run.start`); the real
//! adapter over the door comes on the new interface line, the [`FakeDoor`] stands for it in tests. The rows in [`kit`] are the
//! conformance kit: EVERY implementor of the port runs them (CLAUDE.md 7a.14).
//!
//! There is no module command `workflow.run`: the runner runs in the caller's process over the link the door made. The profile a
//! workflow asks for is only a REQUEST; what the link may do is the meet of it and the starter's permit.

mod fake;
mod handle;
pub mod kit;
mod link;
mod permit;
mod port;
mod request;
mod seat;

pub use fake::FakeDoor;
pub use handle::{HandleBook, RunHandle};
pub use link::RunLink;
pub use permit::{CommandKey, Permit};
pub use port::{Refused, RunStarter};
pub use request::{StartRequest, WorkflowName};
pub use seat::Seat;
