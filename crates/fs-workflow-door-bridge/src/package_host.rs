//! Pattern: Adapter – the one call the workflow host makes to the package host: `package.workflow-ready`, once after each of its hellos.
//!
//! The call is a word of the package host (seat-only on its side), sent with the workflow host's OWN seat stamp: a stamp of the door
//! for this connection with no run in it (the door measures the asker's seat itself). The package host answers by pushing `sync`.
//! Whatever the answer, the host does nothing more with it: a refusal or no reply only means "the package host did not sync now"; the
//! package host's own start syncs again, so nothing is retried here.

use fs_core_command::{Command, Mode, Target, decode_answer, encode};
use fs_core_connector::Client;
use fs_core_door_client::Ask;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};

use crate::module_wire::{Modules, StampDoor};

/// The module and the word of the call.
const PACKAGE_MODULE: &str = "packages";
const READY_WORD: &str = "workflow-ready";

/// What happened to the call. `Unreachable` is the only answer that says nothing about the other side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// The package host answered (accepted or refused: it is its decision).
    Answered,
    /// No connection, no stamp, or no reply.
    Unreachable,
}

/// The caller of the package host.
pub struct PackageHost<M, D> {
    modules: M,
    door: D,
}

impl<M, D> PackageHost<M, D> {
    /// A caller over its two ports.
    #[must_use]
    pub const fn new(modules: M, door: D) -> Self {
        Self { modules, door }
    }
}

impl<M: Modules, D: StampDoor> PackageHost<M, D> {
    /// Says "my workflow host is ready" to the package host, once. Call it after each hello of this host.
    #[must_use]
    pub fn workflow_ready(&self) -> Told {
        self.try_ready()
            .map_or(Told::Unreachable, |()| Told::Answered)
    }

    fn try_ready(&self) -> Option<()> {
        let module = ModuleName::parse(PACKAGE_MODULE).ok()?;
        let word = CommandWord::parse(READY_WORD).ok()?;
        let (stream, audience) = self.modules.open(&module).ok()?;
        let mut client = Client::connect(stream).ok()?;
        let ask = Ask {
            audience,
            connection: client.connection(),
            delegated: None,
            run: None,
        };
        let stamp = self.door.run_stamp(&ask)?;
        let command = Command::new(Mode::Act, Target::Word { module, word }, Vec::new()).ok()?;
        let reply = client.call(Some(stamp), encode(&command).ok()?).ok()?;
        decode_answer(&reply).ok().map(|_| ())
    }
}
