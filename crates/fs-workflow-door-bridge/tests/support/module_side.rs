//! The module side of the whole-path rows: a module host behind its own door client, and the door's answer to a run ask.

use std::os::unix::net::UnixStream;
use std::sync::Arc;

use fs_core_command::{CommandAnswer, Target, decode, encode_answer};
use fs_core_connector::{Accepted, Answer, Handler, Signed, accept};
use fs_core_contract::Acting;
use fs_core_contract::names::{HostName, ParticipantName};
use fs_core_door_client::{Ask, DoorClient, Verified, serve_host};
use fs_core_door_service::{MintRequest, Minter};
use fs_core_value::{BasicValue as _, CheckedName as _, ModuleName, ObjectId};
use fs_workflow_door_bridge::{Modules, StampDoor};

use super::{Clock, Quiet, RUN, Same, Seen, Yes, peer};

/// The module of a step: it verifies the stamp of the call itself, with its own door client, and notes who called.
pub struct ModuleHandler(Arc<Seen>);

impl Handler<Verified> for ModuleHandler {
    fn handle(&self, call: &Verified, body: &[u8]) -> Answer {
        let Ok(command) = decode(body) else {
            return Answer::Refused("not-a-command");
        };
        let Target::Word { word, .. } = command.target() else {
            return Answer::Refused("not-a-word");
        };
        let params = command
            .params()
            .iter()
            .map(|(n, v)| (n.to_string(), v.clone()))
            .collect();
        self.0.sent.lock().unwrap().push((word.to_string(), params));
        self.0.callers.lock().unwrap().push((
            call.stamp().caller().canonical(),
            call.principal().canonical(),
            call.stamp().acting(),
        ));
        let answer = CommandAnswer::Object(ObjectId::parse(RUN).unwrap());
        Answer::Body(encode_answer(&answer).unwrap())
    }
}

/// The sockets of the modules: each open starts a module host on a connection of its own, behind the door key of the test.
pub struct Mods {
    pub seen: Arc<Seen>,
    pub key: fs_core_door_service::DoorKey,
}

impl Modules for Mods {
    type Stream = UnixStream;

    fn open(&self, _module: &ModuleName) -> std::io::Result<(UnixStream, HostName)> {
        let (mine, theirs) = UnixStream::pair()?;
        let accepted: Accepted =
            accept(&mine, &Same).map_err(|_| std::io::Error::other("accept refused"))?;
        let door = DoorClient::new(self.key.public(), "host-m", Arc::new(Clock));
        let seen = self.seen.clone();
        std::thread::spawn(move || {
            let mut stream = mine;
            let _ = serve_host(&mut stream, &accepted, &door, &ModuleHandler(seen), &Quiet);
        });
        Ok((theirs, HostName::parse("host-m").unwrap()))
    }
}

/// The door of the test for the host: the REAL minter makes the run stamp, taking the principal from the parent stamp.
pub struct MintDoor(pub Arc<Minter>);

impl StampDoor for MintDoor {
    fn run_stamp(&self, ask: &Ask) -> Option<Signed> {
        let run = ask.run.as_ref()?;
        let request = MintRequest {
            caller: run.run.clone(),
            acting: Acting::Machine,
            // the asker is the workflow host: the seat the door measured for it is the name the parent stamp was made for
            seat: Some(ParticipantName::parse("host-x").unwrap()),
            delegated: None,
            audience: ask.audience.clone(),
            home: None,
            principal: None,
            peer: peer(),
            connection: ask.connection,
        };
        self.0.mint_run(&request, run.parent(), &Yes).ok()
    }
}
