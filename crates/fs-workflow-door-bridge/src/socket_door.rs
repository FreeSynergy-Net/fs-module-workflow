//! Pattern: Adapter – the door's socket as the host's `StampDoor`: one connection to the door per ask, the ask sent with
//! `request_stamp`, the one refusal or the stamp read back.

use std::io::{Read, Write};

use fs_core_connector::{Client, Signed};
use fs_core_door_client::{Ask, request_stamp};

use crate::StampDoor;

/// The door over its socket. `open` makes the stream to the door's socket, once per ask.
pub struct SocketDoor<F> {
    open: F,
}

impl<F> SocketDoor<F> {
    /// A door that opens its streams with `open`.
    #[must_use]
    pub const fn new(open: F) -> Self {
        Self { open }
    }
}

impl<S: Read + Write, F: Fn() -> std::io::Result<S>> StampDoor for SocketDoor<F> {
    fn run_stamp(&self, ask: &Ask) -> Option<Signed> {
        let stream = (self.open)().ok()?;
        let mut door = Client::connect(stream).ok()?;
        request_stamp(&mut door, ask).ok()
    }
}
