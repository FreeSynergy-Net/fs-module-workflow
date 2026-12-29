//! The initiator kind of a verified door stamp (`Ordered::kind`): only a person acting as themselves is `Person`; a delegated person
//! stamp, a machine and a run are `Bot`; an AI stamp or an AI origin is `Ai`. Every stamp here is minted by the door's own minter and
//! read back through the door client, the way a host sees it.

#![cfg(unix)]

use std::sync::Arc;
use std::time::Duration;

use fs_core_connector::ConnectionFacts;
use fs_core_contract::names::{HostName, ParticipantName};
use fs_core_contract::{Acting, ConnectionId, PeerFacts};
use fs_core_door_client::{DoorClient, Verified};
use fs_core_door_service::{Decider, Declined, DoorKey, MintRequest, Minter};
use fs_core_time::{BootId, Ticks, TicksSource};
use fs_core_value::{CheckedName as _, PartyKind, PersonRef, Reference};
use fs_workflow_door_bridge::Ordered;
use fs_workflow_runner::{InitiatorKind, Origin as _};

struct Clock;

impl TicksSource for Clock {
    fn read(&self) -> Option<(BootId, Ticks)> {
        Some((
            BootId::parse("boot-1").ok()?,
            Ticks::since_boot(Duration::from_secs(200)),
        ))
    }
}

struct Yes;

impl Decider for Yes {
    fn decide(&self, _ask: &MintRequest, _origin: Acting, _epoch: u64) -> Result<(), Declined> {
        Ok(())
    }
}

const AI_CALLER: &str = "urn:uuid:0192f5a0-7b1c-7cde-8f00-123456789abd";
const HOST_CALLER: &str = "urn:uuid:0192f5a0-7b1c-7cde-8f00-0000000000a1";

fn reference(text: &str) -> Reference {
    Reference::parse(text).expect("a reference")
}

fn peer() -> PeerFacts {
    PeerFacts {
        uid: 1000,
        pid: 42,
        started: Ticks::since_boot(Duration::from_millis(5)),
    }
}

fn record(id: &str) -> Option<PersonRef> {
    Some(PersonRef {
        id: reference(id),
        kind: PartyKind::Person,
        frozen_copy: None,
    })
}

fn person(id: &str) -> MintRequest {
    MintRequest {
        caller: reference(id),
        acting: Acting::Person,
        seat: None,
        delegated: None,
        audience: HostName::parse("host-x").expect("a host"),
        audiences: vec![HostName::parse("host-x").expect("a host")],
        home: None,
        principal: None,
        peer: peer(),
        connection: ConnectionId::from_bytes([9; 16]),
    }
}

/// An AI seat acting for the person `person:a`.
fn ai() -> MintRequest {
    MintRequest {
        caller: reference(AI_CALLER),
        acting: Acting::Ai,
        seat: Some(ParticipantName::parse("claude-1").expect("a seat")),
        principal: record("person:a"),
        ..person("person:a")
    }
}

/// A machine (the host) with the person `person:a` as the record of its seat.
fn machine() -> MintRequest {
    MintRequest {
        caller: reference(HOST_CALLER),
        acting: Acting::Machine,
        seat: Some(ParticipantName::parse("host-x").expect("a seat")),
        principal: record("person:a"),
        ..person("person:a")
    }
}

/// A door with a minter and a client that heard the door's epoch.
struct Door {
    minter: Minter,
    client: DoorClient,
    _dir: tempfile::TempDir,
}

impl Door {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        std::fs::set_permissions(
            dir.path(),
            std::os::unix::fs::PermissionsExt::from_mode(0o700),
        )
        .expect("private");
        let minter = Minter::new(
            DoorKey::create(dir.path()).expect("a key"),
            Arc::new(Clock),
            Duration::from_secs(300),
            3,
        )
        .expect("a minter");
        let client = DoorClient::new(
            DoorKey::load(dir.path()).expect("a key").public(),
            "host-x",
            Arc::new(Clock),
        );
        client
            .hear_epoch(&minter.announce_epoch().expect("an epoch"))
            .expect("heard");
        Self {
            minter,
            client,
            _dir: dir,
        }
    }

    fn read(&self, signed: &fs_core_connector::Signed) -> Verified {
        let facts = ConnectionFacts {
            connection: ConnectionId::from_bytes([9; 16]),
            peer: peer(),
        };
        self.client.verify(&facts, Some(signed)).expect("verified")
    }

    /// The stamp of `request`, read back.
    fn stamp(&self, request: &MintRequest) -> Verified {
        self.read(&self.minter.mint(request, &Yes).expect("a stamp"))
    }

    /// The stamp of a run that the host started under the stamp of `parent`.
    fn run_under(&self, parent: &MintRequest) -> Verified {
        let parent = self.minter.mint(parent, &Yes).expect("the parent's stamp");
        let run = self
            .minter
            .mint_run(&machine(), &parent, &Yes)
            .expect("the run's stamp");
        self.read(&run)
    }
}

#[test]
fn a_person_acting_as_themselves_is_a_person() {
    let call = Door::new().stamp(&person("person:a"));
    assert_eq!(call.stamp().acting(), Acting::Person);
    assert!(call.stamp().delegated().is_none());
    assert_eq!(Ordered(&call).kind(), InitiatorKind::Person);
}

#[test]
fn a_delegated_person_stamp_is_a_bot() {
    // The door mints a person stamp with `delegated` only when it names the caller itself; the stamp then carries the delegation.
    let request = MintRequest {
        delegated: Some(reference("person:a")),
        ..person("person:a")
    };
    let call = Door::new().stamp(&request);
    assert_eq!(call.stamp().acting(), Acting::Person);
    assert!(call.stamp().delegated().is_some());
    assert_eq!(Ordered(&call).kind(), InitiatorKind::Bot);
}

#[test]
fn an_ai_stamp_is_an_ai() {
    let call = Door::new().stamp(&ai());
    assert_eq!(call.stamp().acting(), Acting::Ai);
    assert_eq!(Ordered(&call).kind(), InitiatorKind::Ai);
}

#[test]
fn a_delegated_ai_stamp_is_an_ai() {
    let request = MintRequest {
        delegated: Some(reference("person:a")),
        ..ai()
    };
    let call = Door::new().stamp(&request);
    assert_eq!(Ordered(&call).kind(), InitiatorKind::Ai);
}

#[test]
fn a_run_stamp_with_an_ai_origin_is_an_ai() {
    // A stamp that is not a run is its own origin, so a person stamp never has an AI origin; the chain form is a run under an AI.
    let call = Door::new().run_under(&ai());
    assert_eq!(call.stamp().acting(), Acting::Run);
    assert_eq!(call.origin_acting(), Acting::Ai);
    assert_eq!(Ordered(&call).kind(), InitiatorKind::Ai);
}

#[test]
fn a_machine_stamp_is_a_bot() {
    let call = Door::new().stamp(&machine());
    assert_eq!(call.stamp().acting(), Acting::Machine);
    assert_eq!(Ordered(&call).kind(), InitiatorKind::Bot);
}

#[test]
fn a_run_stamp_under_a_person_is_a_bot() {
    let call = Door::new().run_under(&person("person:a"));
    assert_eq!(call.stamp().acting(), Acting::Run);
    assert_eq!(call.origin_acting(), Acting::Person);
    assert_eq!(Ordered(&call).kind(), InitiatorKind::Bot);
}
