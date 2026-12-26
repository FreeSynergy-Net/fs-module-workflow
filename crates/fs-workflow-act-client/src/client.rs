//! Pattern: Adapter – one act: connect, take the stamp of this connection, call, read the answer.

use std::io::{Read, Write};

use fs_core_command::{Command, CommandAnswer, decode_answer, encode};
use fs_core_connector::{CallError, Client, Signed};

use crate::answers::{BAD_ANSWER, COMMAND_BAD, NO_STAMP, REFUSED, UNREACHABLE, refused};

/// Where the stamp of a connection comes from (the door side; the client never makes one).
pub trait ActStamps {
    /// The stamp made for the connection with this id, or `None` when the door gives none.
    fn for_act(&self, connection: &[u8; 16]) -> Option<Signed>;
}

/// Does an act at the workflow host. `open` makes the stream to the host's socket, once per act.
pub struct ActClient<F> {
    open: F,
}

impl<F> ActClient<F> {
    /// A client that opens its streams with `open`.
    #[must_use]
    pub const fn new(open: F) -> Self {
        Self { open }
    }
}

impl<S: Read + Write, F: Fn() -> std::io::Result<S>> ActClient<F> {
    /// Does `command` for the holder of the stamp the door gives for this connection.
    #[must_use]
    pub fn act(&self, command: &Command, stamps: &dyn ActStamps) -> CommandAnswer {
        let Ok(stream) = (self.open)() else {
            return refused(UNREACHABLE);
        };
        let Ok(mut client) = Client::connect(stream) else {
            return refused(UNREACHABLE);
        };
        let Some(stamp) = stamps.for_act(client.connection().as_bytes()) else {
            return refused(NO_STAMP);
        };
        let Ok(body) = encode(command) else {
            return refused(COMMAND_BAD);
        };
        match client.call(Some(stamp), body) {
            Ok(bytes) => decode_answer(&bytes).unwrap_or_else(|_| refused(BAD_ANSWER)),
            Err(CallError::Refused) => refused(REFUSED),
            Err(_) => refused(UNREACHABLE),
        }
    }
}
