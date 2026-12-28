//! The core maker: the modules a program links in, made in the order they need each other, each served over an in-process pair that the host
//! checks like a socket, and kept by one host that judges every level with the module host's own handshake.
//!
//! Pattern: Registry of Abstract Factories (`maker`), Facade over the connector's in-process pair (`maker_link`, `maker_all`), Facade over the
//! module host's handshake (`maker_host`). Carried unchanged from the core starter (the maker is a part of the workflow module).

#![cfg(unix)]
#![deny(missing_docs)]
#![warn(clippy::pedantic)]

pub mod maker;
pub mod maker_all;
pub mod maker_host;
pub mod maker_link;
pub mod sheet_maker;

pub use maker::{Maker, MakerError, Makers};
pub use maker_all::{LinkAllRefused, link_all};
pub use maker_host::{HostRefused, LinkedHost};
pub use maker_link::{LinkRefused, Linked, MakeRefused, Serves, Start, link};
pub use sheet_maker::SheetMaker;
