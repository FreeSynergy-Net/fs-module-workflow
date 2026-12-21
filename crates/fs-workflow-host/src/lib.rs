//! Pattern: Ports and Adapters – the workflow module on the object host: the layered workflow records behind ONE port of the host's
//! store, the install path, and the run entry on the caller's own link.
//!
//! Prototype slice of order 1c S4. The host (`fs-kernel-object-host`) offers no in-process record API with two layers yet, so the
//! port [`RecordShelf`] is the exact shape the host has to offer (see the report); everything here is written against that port and
//! a fake, never against unreleased host code.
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

mod install;
mod link_store;
mod runner;
mod shelf;

#[cfg(feature = "fake")]
pub mod fake;

pub use install::{Installed, PackageSource, install_package};
pub use link_store::LinkStore;
pub use runner::HostRunner;
pub use shelf::{RecordShelf, ShelfSource};

pub use fs_workflow_run::Subject;
