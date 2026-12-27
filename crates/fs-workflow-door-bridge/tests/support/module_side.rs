//! The module side of the whole-path rows: a module host behind its own door client, and the door's answer to a run ask.

use std::sync::Arc;

use fs_core_command::{CommandAnswer, Target, decode, encode_answer};
use fs_core_connector::{Accepted, Answer, Handler, accept_with_node};
use fs_core_contract::names::{HostName, ParticipantName};
use fs_core_contract::{Acting, PeerFacts};
use fs_core_door_client::{DoorClient, Verified, serve_host};
use fs_core_door_service::{Minter, Seated, Seats, serve_door};
use fs_core_os::{Link, fake::link_pair};
use fs_core_value::{BasicValue as _, CheckedName as _, ModuleName, ObjectId, Reference};
use fs_workflow_door_bridge::Modules;

use super::{Clock, Quiet, RUN, Seen, Yes};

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
            .map(|(n, v)| {
                let text = match v {
                    fs_core_command::Param::Text(text) => text.clone(),
                    fs_core_command::Param::List(_) => String::new(),
                };
                (n.to_string(), text)
            })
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
    type Stream = Link;

    fn open(&self, _module: &ModuleName) -> std::io::Result<(Link, HostName)> {
        let (mine, theirs) = link_pair().map_err(|_| std::io::Error::other("no link"))?;
        let accepted: Accepted = accept_with_node(&super::same(), &mine)
            .map_err(|_| std::io::Error::other("accept refused"))?;
        let door = DoorClient::new(self.key.public(), "host-m", Arc::new(Clock));
        let seen = self.seen.clone();
        std::thread::spawn(move || {
            let mut stream = mine;
            let _ = serve_host(&mut stream, &accepted, &door, &ModuleHandler(seen), &Quiet);
        });
        Ok((theirs, HostName::parse("host-m").unwrap()))
    }
}

/// The seat table of the test door: the one process that asks, the workflow host, is seated under the name its stamps are made for.
pub struct HostSeats;

impl Seats for HostSeats {
    fn seat_of(&self, _peer: &PeerFacts) -> Option<Seated> {
        Some(Seated {
            audiences: vec![
                HostName::parse("host-x").unwrap(),
                HostName::parse("host-m").unwrap(),
            ],
            caller: Reference::parse("urn:uuid:0192f5a0-7b1c-7cde-8f00-00000000f001").unwrap(),
            acting: Acting::Machine,
            seat: Some(ParticipantName::parse("host-x").unwrap()),
            home: None,
            principal: None,
        })
    }
}

/// The door's socket of the test: every open starts the REAL door service (`serve_door`: the door measures the asker, the real minter
/// makes the run stamp from the parent stamp).
pub fn door_socket(minter: Arc<Minter>) -> impl Fn() -> std::io::Result<Link> {
    move || {
        let (mine, theirs) = link_pair().map_err(|_| std::io::Error::other("no link"))?;
        let accepted: Accepted = accept_with_node(&super::same(), &mine)
            .map_err(|_| std::io::Error::other("accept refused"))?;
        let minter = minter.clone();
        std::thread::spawn(move || {
            let mut stream = mine;
            let _ = serve_door(&mut stream, &accepted, &minter, &HostSeats, &Yes, &Quiet);
        });
        Ok(theirs)
    }
}
