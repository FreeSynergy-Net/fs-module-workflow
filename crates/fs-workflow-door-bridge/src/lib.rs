//! The workflow host's ports over the door client.
//!
//! * [`OwnerGate`]: the Act path starts a run only for the owner of the installation, acting as themselves, and only while writes are
//!   open (a run is a write). The decision is the door client's own ([`OwnerRule`], [`Verified::write`]); this is the adapter.
//! * [`Ordered`]: a verified call as the origin of a run: its principal is who ordered it (the door states it from its own records;
//!   nothing else names who ordered a run), and only it can give a run ask its parent stamp.
//! * [`ModuleWire`]: the runner's wire over the connector and the door: one connection per module, one RUN stamp for it (the door takes the
//!   principal from the stamp of the call the run starts from).
//! * [`SocketDoor`]: the door's socket as the wire's [`StampDoor`] (`request_stamp`; the door measures the asker's seat itself).
//! * [`SeatStamps`]: the caller half of an act: the door's stamp for the caller's connection to the workflow host.
//! * [`FixedModules`]: a fixed table of module sockets and host names as the wire's [`Modules`].
//! * [`PackageHostSeat`]: the install push's seat check (exactly the package host's seat, acting as a machine or as a run of one of its jobs).
//! * [`PackageHost`]: the one call to the package host, `workflow-ready` after each hello, with the host's own seat stamp.
//! * [`PlanInputs`] and [`RunStart`]: the declared inputs of a workflow read from its plan, and a start as a run of that plan.
//!
//! Pattern: Adapter (two ports of the module, one door type). No decision is made here.

#[cfg(unix)]
mod fixed_modules;
mod gate;
mod module_wire;
mod ordered;
mod package_host;
mod package_seat;
mod seat_stamps;
mod socket_door;
mod start;

#[cfg(unix)]
pub use fixed_modules::FixedModules;
pub use gate::{AI_SEAT_REFUSED, OwnerGate};
pub use module_wire::{ModuleLink, ModuleWire, Modules, StampDoor};
pub use ordered::Ordered;
pub use package_host::{PackageHost, Told};
pub use package_seat::PackageHostSeat;
pub use seat_stamps::SeatStamps;
pub use socket_door::SocketDoor;
pub use start::{
    Bindings, Installed, PROGRAM_NOT_INSTALLED, PlanInputs, Plans, RunStart, check_installed,
};
