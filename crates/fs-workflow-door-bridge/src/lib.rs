//! The workflow host's ports over the door client.
//!
//! * [`OwnerGate`]: the Act path starts a run only for the owner of the installation, acting as themselves, and only while writes are
//!   open (a run is a write). The decision is the door client's own ([`OwnerRule`], [`Verified::write`]); this is the adapter.
//! * [`Ordered`]: the principal of a verified call as the [`Origin`] of a run. The door states it from its own records of the actor;
//!   nothing else names who ordered a run.
//!
//! * [`PlanInputs`] and [`RunStart`]: the declared inputs of a workflow read from its plan, and a start as a run of that plan.
//!
//! Pattern: Adapter (two ports of the module, one door type). No decision is made here.

mod gate;
mod ordered;
mod start;

pub use gate::OwnerGate;
pub use ordered::Ordered;
pub use start::{PlanInputs, Plans, RunStart};
