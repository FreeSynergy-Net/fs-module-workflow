//! The two adapters over a REAL verified call: a stamp minted by the door's own minter and read back through the door client.

#![cfg(unix)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use fs_core_connector::ConnectionFacts;
use fs_core_contract::names::{HostName, ParticipantName};
use fs_core_contract::{Acting, ConnectionId, PeerFacts};
use fs_core_door_client::{DoorClient, Verified};
use fs_core_door_service::{Decider, Declined, DoorKey, MintRequest, Minter};
use fs_core_time::{BootId, Ticks, TicksSource};
use fs_core_value::{CheckedName as _, PartyKind, PersonRef, Reference};
use fs_workflow_act_handler::Gate;
use fs_workflow_door_bridge::{AI_SEAT_REFUSED, Ordered, OwnerGate};
use fs_workflow_runner::Origin as _;

struct Clock(Mutex<Ticks>);

impl TicksSource for Clock {
    fn read(&self) -> Option<(BootId, Ticks)> {
        Some((BootId::parse("boot-1").ok()?, *self.0.lock().unwrap()))
    }
}

struct Yes;

impl Decider for Yes {
    fn decide(&self, _ask: &MintRequest, _origin: Acting, _epoch: u64) -> Result<(), Declined> {
        Ok(())
    }
}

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

/// Mints a stamp for `request` and reads it back through the door client of that connection, the way a host sees it.
fn verified(request: &MintRequest) -> Verified {
    seen(request, true)
}

/// The same; `hear` says whether the door client heard the door's epoch (without it writes stay closed).
fn seen(request: &MintRequest, hear: bool) -> Verified {
    let clock = Arc::new(Clock(Mutex::new(Ticks::since_boot(Duration::from_secs(
        200,
    )))));
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::set_permissions(
        dir.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .expect("private");
    let minter = Minter::new(
        DoorKey::create(dir.path()).expect("a key"),
        clock.clone(),
        Duration::from_secs(300),
        3,
    )
    .expect("a minter");
    let signed = minter.mint(request, &Yes).expect("a stamp");
    let door = DoorClient::new(
        DoorKey::load(dir.path()).expect("a key").public(),
        "host-x",
        clock,
    );
    if hear {
        door.hear_epoch(&minter.announce_epoch().expect("an epoch"))
            .expect("heard");
    }
    let facts = ConnectionFacts {
        connection: request.connection,
        peer: peer(),
    };
    door.verify(&facts, Some(&signed)).expect("verified")
}

#[test]
fn the_owner_acting_as_themselves_passes() {
    let gate = OwnerGate::of(reference("person:a"));
    assert_eq!(gate.admits(&verified(&person("person:a"))), Ok(()));
}

#[test]
fn another_person_is_refused_as_not_owner() {
    let gate = OwnerGate::of(reference("person:a"));
    assert_eq!(
        gate.admits(&verified(&person("person:b"))),
        Err("not-owner")
    );
}

#[test]
fn an_ai_acting_for_the_owner_is_refused_as_an_ai_seat() {
    let request = MintRequest {
        caller: reference("urn:uuid:0192f5a0-7b1c-7cde-8f00-123456789abd"),
        acting: Acting::Ai,
        delegated: Some(reference("person:a")),
        principal: Some(PersonRef {
            id: reference("person:a"),
            kind: PartyKind::Person,
            frozen_copy: None,
        }),
        ..person("person:a")
    };
    let call = verified(&request);
    let gate = OwnerGate::of(reference("person:a"));
    assert_eq!(gate.admits(&call), Err(AI_SEAT_REFUSED));
    assert_eq!(Ordered(&call).principal(), reference("person:a"));
}

#[test]
fn an_ai_seat_that_is_the_owner_itself_is_refused_before_the_owner_rule() {
    // A profile that wrongly lists the word for an AI seat changes nothing: the verified stamp says AI, whoever the caller is.
    let request = MintRequest {
        caller: reference("urn:uuid:0192f5a0-7b1c-7cde-8f00-123456789abd"),
        acting: Acting::Ai,
        seat: Some(ParticipantName::parse("claude-1").expect("a seat")),
        principal: Some(PersonRef {
            id: reference("person:a"),
            kind: PartyKind::Person,
            frozen_copy: None,
        }),
        ..person("person:a")
    };
    let gate = OwnerGate::of(reference("person:a"));
    assert_eq!(gate.admits(&verified(&request)), Err(AI_SEAT_REFUSED));
}

#[test]
fn the_origin_of_a_run_is_the_principal_of_the_verified_call() {
    let call = verified(&person("person:a"));
    assert_eq!(Ordered(&call).principal(), reference("person:a"));
}

#[test]
fn a_door_client_that_heard_no_epoch_stops_the_start_as_writes_stopped() {
    let gate = OwnerGate::of(reference("person:a"));
    let call = seen(&person("person:a"), false);
    assert_eq!(gate.admits(&call), Err("writes-stopped"));
}

#[test]
fn an_ai_origin_through_a_run_stamp_is_refused_as_an_ai_seat() {
    // The chain form: an AI starts a run, the run asks for its own stamp (acting run), the stamp keeps the AI as its origin; the gate
    // reads the origin of the verified stamp, so the run's own start of a workflow is refused like the AI's.
    let clock = Arc::new(Clock(Mutex::new(Ticks::since_boot(Duration::from_secs(
        200,
    )))));
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::set_permissions(
        dir.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .expect("private");
    let minter = Minter::new(
        DoorKey::create(dir.path()).expect("a key"),
        clock.clone(),
        Duration::from_secs(300),
        3,
    )
    .expect("a minter");
    let ai = MintRequest {
        caller: reference("urn:uuid:0192f5a0-7b1c-7cde-8f00-123456789abd"),
        acting: Acting::Ai,
        seat: Some(ParticipantName::parse("claude-1").expect("a seat")),
        principal: Some(PersonRef {
            id: reference("person:a"),
            kind: PartyKind::Person,
            frozen_copy: None,
        }),
        ..person("person:a")
    };
    let parent = minter.mint(&ai, &Yes).expect("the AI's stamp");
    let host = MintRequest {
        caller: reference("urn:uuid:0192f5a0-7b1c-7cde-8f00-0000000000a1"),
        acting: Acting::Machine,
        seat: Some(ParticipantName::parse("host-x").expect("a seat")),
        principal: None,
        ..person("person:a")
    };
    let run = minter
        .mint_run(&host, &parent, &Yes)
        .expect("the run's stamp");
    let door = DoorClient::new(
        DoorKey::load(dir.path()).expect("a key").public(),
        "host-x",
        clock,
    );
    door.hear_epoch(&minter.announce_epoch().expect("an epoch"))
        .expect("heard");
    let facts = ConnectionFacts {
        connection: host.connection,
        peer: peer(),
    };
    let call = door.verify(&facts, Some(&run)).expect("verified");
    assert_eq!(call.stamp().acting(), Acting::Run);
    assert_eq!(call.origin_acting(), Acting::Ai);
    let gate = OwnerGate::of(reference("person:a"));
    assert_eq!(gate.admits(&call), Err(AI_SEAT_REFUSED));
}
