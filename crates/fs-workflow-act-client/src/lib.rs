//! The caller's half of the Act path.
//!
//! A door stamp is bound to ONE connection, and the id of a connection only exists after the host's hello. So the order is fixed: open
//! the connection, read its id, ask the stamp source for the stamp of THAT connection, then send the command. The client never makes a
//! stamp; no stamp, an unreachable host and a refusal are all answers (`CommandAnswer::Refused`), never a panic.
//!
//! Pattern: Adapter (the connector's `Client` as "do this command and answer"), with the stamp source as a port.

mod answers;
mod client;

pub use client::{ActClient, ActStamps};
