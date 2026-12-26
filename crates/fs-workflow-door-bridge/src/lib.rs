//! The workflow host's ports over the door client.
//!
//! * [`OwnerGate`]: the Act path starts a run only for the owner of the installation, acting as themselves, and only while writes are
//!   open (a run is a write). The decision is the door client's own ([`OwnerRule`], [`Verified::write`]); this is the adapter.
//! * [`Ordered`]: a verified call as the origin of a run: its principal is who ordered it (the door states it from its own records;
//!   nothing else names who ordered a run), and only it can give a run ask its parent stamp.
//! * [`ModuleWire`]: the runner's wire over the connector and the door: one connection per module, one RUN stamp for it (the door takes the
//!   principal from the stamp of the call the run starts from).
//! * [`SocketDoor`]: the door's socket as the wire's [`StampDoor`] (`request_stamp`; the door measures the asker's seat itself).
//! * [`PlanInputs`] and [`RunStart`]: the declared inputs of a workflow read from its plan, and a start as a run of that plan.
//!
//! Pattern: Adapter (two ports of the module, one door type). No decision is made here.

mod gate;
mod module_wire;
mod ordered;
mod socket_door;
mod start;

pub use gate::OwnerGate;
pub use module_wire::{ModuleLink, ModuleWire, Modules, StampDoor};
pub use ordered::Ordered;
pub use socket_door::SocketDoor;
pub use start::{PlanInputs, Plans, RunStart};
