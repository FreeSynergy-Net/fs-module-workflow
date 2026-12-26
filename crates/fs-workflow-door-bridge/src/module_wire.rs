//! Pattern: Adapter – the runner's `Wire` over the connector and the door: one connection to a module, one RUN stamp for it.
//!
//! The stamp of a connection is bound to that connection, and a host never passes a caller's stamp on. So for each module a run
//! calls: open the stream, read the connection id from the hello, ask the door for the stamp of a run (the run's reference and the
//! stamp of the call it starts from; the door takes the principal from its own signature on that stamp), and send every command of the
//! run on that connection with that stamp.

use std::io::{Read, Write};
use std::sync::Mutex;

use fs_core_command::{Command, CommandAnswer, decode_answer, encode};
use fs_core_connector::{CallError, Client, Signed};
use fs_core_contract::names::HostName;
use fs_core_door_client::{Ask, RunOf};
use fs_core_value::{ModuleName, Reference};
use fs_workflow_runner::{Link, Wire, WireError};

use crate::Received;

/// Where the modules are: a stream to the socket of a module, and the name of the host that stamps are made for.
pub trait Modules {
    /// The stream to a module.
    type Stream: Read + Write;

    /// Opens the stream to `module` and names its host (the audience of its stamps).
    ///
    /// # Errors
    /// The error of the system when there is no such socket.
    fn open(&self, module: &ModuleName) -> std::io::Result<(Self::Stream, HostName)>;
}

/// The door, as far as a host needs it: one stamp for an ask. The real one is the door's socket (`fs_core_door_client::request_stamp`).
pub trait StampDoor {
    /// The stamp for `ask`, or `None` when the door gives none (one equal refusal, whatever the cause).
    fn run_stamp(&self, ask: &Ask) -> Option<Signed>;
}

/// The runner's wire over the modules and the door.
pub struct ModuleWire<M, D> {
    modules: M,
    door: D,
}

impl<M, D> ModuleWire<M, D> {
    /// A wire over its two ports.
    #[must_use]
    pub const fn new(modules: M, door: D) -> Self {
        Self { modules, door }
    }
}

/// One open connection to a module with its run stamp.
pub struct ModuleLink<S: Read + Write> {
    client: Mutex<Client<S>>,
    stamp: Signed,
}

impl<M: Modules, D: StampDoor> Wire<Received> for ModuleWire<M, D> {
    type Link = ModuleLink<M::Stream>;

    fn connect(
        &self,
        module: &ModuleName,
        run: &Reference,
        origin: &Received,
    ) -> Result<Self::Link, WireError> {
        let (stream, audience) = self
            .modules
            .open(module)
            .map_err(|_| WireError("module-unreachable"))?;
        let client = Client::connect(stream).map_err(|_| WireError("module-unreachable"))?;
        let ask = Ask {
            audience,
            connection: client.connection(),
            delegated: None,
            run: Some(RunOf {
                run: run.clone(),
                parent: origin.parent().clone(),
            }),
        };
        let stamp = self
            .door
            .run_stamp(&ask)
            .ok_or(WireError("run-stamp-refused"))?;
        Ok(ModuleLink {
            client: Mutex::new(client),
            stamp,
        })
    }
}

impl<S: Read + Write> Link for ModuleLink<S> {
    fn send(&self, command: &Command) -> Result<CommandAnswer, WireError> {
        let body = encode(command).map_err(|_| WireError("command-not-encoded"))?;
        let mut client = self
            .client
            .lock()
            .map_err(|_| WireError("module-unreachable"))?;
        let bytes = client
            .call(Some(self.stamp.clone()), body)
            .map_err(|error| match error {
                CallError::Refused => WireError("module-refused"),
                _ => WireError("module-unreachable"),
            })?;
        decode_answer(&bytes).map_err(|_| WireError("module-answer-bad"))
    }
}
