//! Pattern: Ports and Adapters – the workflow module on the object host: the layered workflow records behind ONE port of the host's
//! store, the install path, and the run entry on the caller's own link.
//!
//! Slice of order 1c S4 on the released generic ports of `fs-object-host` 0.2.0: `RecordShelf` (read, own layer) and `ShippedShelf`
//! (shipped layer, install path only) over `Fields`. A codec maps a workflow record to the two layers by the field names of the kind
//! sheet; there is no port of this crate's own.
//!
//! * **Install path** ([`install_package`]): the ONLY place that builds the store carrying the install role. It is built inside the
//!   function and never returned or stored, so no client link, handler or caller can reach it; the shipped layers come ONLY from
//!   the files of the package's own folder ([`PackageSource`]), never from layers a caller hands in.
//! * **Client links** ([`LinkStore`]): the role of a link is its own identity (a person writes both layers, a bot or an AI seat
//!   neither); a link never picks a role.
//! * **Run entry** ([`HostRunner`]): starts a stored workflow by name through the runner on the caller's link, about a typed
//!   [`Subject`]; what the workflow sends the door judges (the host's default audience is people in person, so a run on any other seat is refused there).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod codec;
mod install;
mod link_store;
mod metadata_wire;
mod package_files;
mod run_request;
mod runner;
mod shelf;
mod wire;
mod wire_parts;
#[cfg(test)]
mod wire_parts_tests;

#[cfg(feature = "fake")]
pub mod fake;

pub use codec::{own_fields, shipped_fields};
pub use install::{Installed, PackageSource, install_package};
pub use link_store::LinkStore;
pub use run_request::RunRequest;
pub use runner::HostRunner;
pub use shelf::{ShelfSource, WorkflowShelf};

pub use fs_workflow_run::Subject;
