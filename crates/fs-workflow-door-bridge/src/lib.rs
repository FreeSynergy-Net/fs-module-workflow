//! The workflow host's ports over the door client.
//!
//! * [`OwnerGate`]: the Act path starts a run only for the owner of the installation, acting as themselves, and only while writes are
//!   open (a run is a write). The decision is the door client's own ([`OwnerRule`], [`Verified::write`]); this is the adapter.
//! * [`Received`] and [`KeepStamp`]: a verified call kept together with the stamp it came with; its principal is the [`Origin`] of a run
//!   (the door states it from its own records; nothing else names who ordered a run), its stamp is the parent a run asks the door about.
//! * [`ModuleWire`]: the runner's wire over the connector and the door: one connection per module, one RUN stamp for it (the door takes the
//!   principal from the stamp of the call the run starts from).
//! * [`PlanInputs`] and [`RunStart`]: the declared inputs of a workflow read from its plan, and a start as a run of that plan.
//!
//! Pattern: Adapter (two ports of the module, one door type). No decision is made here.

mod gate;
mod module_wire;
mod received;
mod start;

pub use gate::OwnerGate;
pub use module_wire::{ModuleLink, ModuleWire, Modules, StampDoor};
pub use received::{KeepStamp, Received};
pub use start::{PlanInputs, Plans, RunStart};
