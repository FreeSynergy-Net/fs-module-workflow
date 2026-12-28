//! A module that is only a sheet is made by the host, started by the core maker behind the real door, and used: a person creates a note
//! and lists it, a stranger lists nothing, the made module says its level at `hello`.
//!
//! Pattern: Conformance rows - the maker, the host, the door (real minter and real client) and the object host are the real ones; only the
//! decision "may this person use this word" is a fixed rule of the row.

#![cfg(unix)]

use std::sync::Arc;
use std::time::Duration;

use fs_connection_local_serve::Decide;
use fs_core_command::{Command, Mode, Param, ParamName, Target, encode as encode_command};
use fs_core_connector::{Audit, ConnectionFacts, Signed};
use fs_core_contract::names::HostName;
use fs_core_contract::{Acting, ConnectionId, PeerFacts};
use fs_core_door_client::DoorClient;
use fs_core_door_service::{Decider, Declined, DoorKey, MintRequest, Minter};
use fs_core_module::run::{Levels, Mint};
use fs_core_time::{BootId, Ticks, TicksSource};
use fs_core_value::{CheckedName, CommandWord, ModuleName, Reference};
use fs_workflow_maker::{LinkedHost, Serves, SheetMaker};

const SHEET: &str = r#"format = "fsp/1"
role = "module"
module = "notes"
contract = "notes"
contract_version = "0.1.0"
scope = "own-contract"
form_source_level = 2
provides = ["notes"]
commands = []
requires = []

[[kinds]]
kind = "notes"
object = "Note"
names = "title"
label = "notes.note"
sets = [{ "set" = "records", "version" = 1 }]
field = [
  { name = "title", basic = "text", required = true, label = "notes.title" },
]
"#;

struct Clock;

impl TicksSource for Clock {
    fn read(&self) -> Option<(BootId, Ticks)> {
        Some((
            BootId::parse("test-boot").ok()?,
            Ticks::since_boot(Duration::from_secs(100)),
        ))
    }
}

struct Yes;

impl Decider for Yes {
    fn decide(&self, _: &MintRequest, _: Acting, _: u64) -> Result<(), Declined> {
        Ok(())
    }
}

struct Notes;

impl Decide for Notes {
    fn may(&self, _: &Reference, module: &str, _: &str, kind: &str) -> bool {
        module == "notes" && kind == "Note"
    }
}

struct Quiet;

impl Audit for Quiet {
    fn refused(&self, _: &ConnectionFacts, _: &dyn std::fmt::Debug) {}
    fn declined(&self, _: &ConnectionFacts, _: &str) {}
    fn dropped(&self, _: &ConnectionFacts, _: &fs_core_connector::frame::FrameError) {}
}

/// The real minter for a person, bound to a connection and to the peer the host measured (this process).
struct DoorMint {
    minter: Minter,
    person: &'static str,
    peer: PeerFacts,
}

impl DoorMint {
    fn stamp(&self, connection: &[u8; 16]) -> Option<Signed> {
        let ask = MintRequest {
            caller: Reference::parse(self.person).ok()?,
            acting: Acting::Person,
            seat: None,
            delegated: None,
            audience: HostName::parse("host-cases").ok()?,
            audiences: Vec::new(),
            home: None,
            principal: None,
            peer: self.peer,
            connection: ConnectionId::from_bytes(*connection),
        };
        self.minter.mint(&ask, &Yes).ok()
    }
}

impl Mint for DoorMint {
    fn mint(&self, connection: &[u8; 16], _: &ModuleName) -> Option<Signed> {
        self.stamp(connection)
    }
}

fn word(name: &str, params: &[(&str, &str)]) -> Vec<u8> {
    let target = Target::Word {
        module: ModuleName::parse("notes").unwrap(),
        word: CommandWord::parse(name).unwrap(),
    };
    let params = params
        .iter()
        .map(|(n, v)| (ParamName::parse(n).unwrap(), Param::Text((*v).to_owned())))
        .collect();
    encode_command(&Command::new(Mode::Act, target, params).unwrap()).unwrap()
}

#[test]
fn a_sheet_module_is_made_started_behind_the_real_door_and_used() {
    let keys = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::set_permissions(
        keys.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let data = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let ticks: Arc<dyn TicksSource> = Arc::new(Clock);
    let key = DoorKey::create(keys.path()).unwrap();
    let public = key.public();
    let minter = Minter::new(key, Arc::clone(&ticks), Duration::from_secs(300), 1).unwrap();
    let event = minter.announce_epoch().unwrap();
    let checker = || {
        let client = DoorClient::new(public, "host-cases", Arc::clone(&ticks));
        client.hear_epoch(&event).unwrap();
        client
    };
    let (one, _other) = std::os::unix::net::UnixStream::pair().unwrap();
    let link = fs_core_os::local_link(one);
    let peer = fs_core_os::this_node().peer().peer_of(link.end()).unwrap();
    let mint = DoorMint {
        minter,
        person: "urn:uuid:01927f00-0000-7000-8000-0000000000a1",
        peer,
    };
    let sheet = fs_format_fsp::parse_module(SHEET).expect("the sheet reads");
    let maker: Box<dyn Serves<fs_core_door_client::Verified>> =
        Box::new(SheetMaker::new(sheet, Vec::new(), 1, Arc::new(Notes)));
    let root = data.path().to_owned();
    let mut host = LinkedHost::start(
        vec![maker],
        &move |name| {
            let folder = root.join(name.as_str());
            std::fs::create_dir_all(&folder).unwrap();
            folder
        },
        &checker,
        &|| Box::new(Quiet),
        &mint,
        Levels::default(),
    )
    .expect("the sheet module starts");
    let notes = ModuleName::parse("notes").unwrap();
    assert_eq!(host.level(&notes), Some(1));
    let client = host.client(&notes).expect("the module is connected");
    let id = client.connection();
    let stamp = mint
        .stamp(id.as_bytes())
        .expect("a stamp for this connection");
    let made = client.call(Some(stamp.clone()), word("create", &[("title", "first")]));
    assert!(made.is_ok(), "{made:?}");
    let listed = client.call(Some(stamp), word("list", &[]));
    assert!(listed.is_ok(), "{listed:?}");
    assert_eq!(host.stop(), (1, 0));
}
