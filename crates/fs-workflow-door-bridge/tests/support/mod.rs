//! The parts of the Act path rows: a clock, a door, a host with its fakes (module, plans, log) and one real act over a real connection.

#![cfg(all(unix, fs_core_os_fake))]
#![allow(dead_code)]

mod module_side;

pub use module_side::{Mods, door_socket};

use std::sync::{Arc, Mutex};
use std::time::Duration;

use fs_core_command::{Command, CommandAnswer, Mode, ParamName, Target, WorkflowName};
use fs_core_connector::{Accepted, Audit, ConnectionFacts, Signed, accept_with_node};
use fs_core_contract::names::HostName;
use fs_core_contract::{Acting, ConnectionId, PeerFacts};
use fs_core_door_client::{DoorClient, serve_host};
use fs_core_door_service::{Decider, Declined, DoorKey, MintRequest, Minter};
use fs_core_os::fake::{FakeNode, link_pair};
use fs_core_os::{AwayReason, Refusal};
use fs_core_time::{BootId, Ticks, TicksSource};
use fs_core_value::{
    BasicValue as _, CheckedName as _, CommandWord, KindName, ModuleName, ObjectId, Reference,
};
use fs_workflow_act_client::{ActClient, ActStamps};
use fs_workflow_act_handler::ActHandler;
use fs_workflow_door_bridge::{ModuleWire, OwnerGate, PlanInputs, Plans, RunStart, SocketDoor};
use fs_workflow_runner::{
    ArgSource, CallStep, CommandDeclaration, CommandDeclarations, LogRefused, PlanDigest,
    RunHeader, RunLog, RunPlan, RunState, Runner, StepRecord,
};

pub const RUN: &str = "0193a5c0-7d3e-7000-8000-0000000000aa";

pub struct Clock;

impl TicksSource for Clock {
    fn read(&self) -> Option<(BootId, Ticks)> {
        Some((
            BootId::parse("boot-1").ok()?,
            Ticks::since_boot(Duration::from_secs(200)),
        ))
    }
}

pub struct Yes;

impl Decider for Yes {
    fn decide(&self, _ask: &MintRequest, _origin: Acting, _epoch: u64) -> Result<(), Declined> {
        Ok(())
    }
}

pub fn peer() -> PeerFacts {
    PeerFacts {
        uid: 1000,
        pid: 42,
        started: Ticks::since_boot(Duration::from_millis(5)),
    }
}

/// A scripted node whose peer is the fixed test peer and runs as the same user as this process.
pub fn same() -> FakeNode {
    FakeNode::new(Ok(peer()), Err(Refusal::Away(AwayReason::NotAnswered))).with_me(peer().uid)
}

pub struct Quiet;

impl Audit for Quiet {
    fn refused(&self, _facts: &ConnectionFacts, _reason: &dyn std::fmt::Debug) {}
    fn declined(&self, _facts: &ConnectionFacts, _code: &str) {}
    fn dropped(&self, _facts: &ConnectionFacts, _why: &fs_core_connector::frame::FrameError) {}
}

pub type Params = Vec<(String, String)>;

/// What the fake module side and the fake log saw.
#[derive(Default)]
pub struct Seen {
    /// What the module saw of each call: the caller, the principal and how it acts.
    pub callers: Mutex<Vec<(String, String, Acting)>>,
    pub sent: Mutex<Vec<(String, Params)>>,
    pub headers: Mutex<Vec<RunHeader>>,
    pub steps: Mutex<Vec<(u32, RunState)>>,
}

pub struct World(pub Arc<Seen>);

impl RunLog for World {
    fn begin(&self, header: &RunHeader) -> Result<ObjectId, LogRefused> {
        self.0.headers.lock().unwrap().push(header.clone());
        Ok(ObjectId::parse(RUN).unwrap())
    }
    fn step_done(
        &self,
        _run: &ObjectId,
        record: &StepRecord,
        state: RunState,
    ) -> Result<(), LogRefused> {
        self.0.steps.lock().unwrap().push((record.position, state));
        Ok(())
    }
}

impl CommandDeclarations for World {
    fn declaration(&self, _module: &ModuleName, word: &CommandWord) -> Option<CommandDeclaration> {
        (word.as_str() == "create").then(|| CommandDeclaration {
            word: word.clone(),
            kind: KindName::parse("Task").unwrap(),
            activity: "Create".to_owned(),
            outcome: false,
            human_only: false,
            ai_forbidden: false,
        })
    }
}

/// Every program counts as installed in these rows (the plans here are bound to none).
pub struct Everything;

impl fs_workflow_door_bridge::Installed for Everything {
    fn is_active(&self, _program: &fs_core_value::ProgramName) -> bool {
        true
    }
}

pub struct Table;

impl<V> fs_workflow_door_bridge::Bindings<V> for Table {
    fn workflow_for_word(&self, _: &V, _: &ModuleName, _: &CommandWord) -> Option<WorkflowName> {
        None
    }
}

impl Plans for Table {
    fn plan(&self, name: &WorkflowName) -> Option<RunPlan> {
        (name.as_str() == "object.create.direct").then(|| {
            let step = CallStep {
                module: ModuleName::parse("tasks").unwrap(),
                word: CommandWord::parse("create").unwrap(),
                args: vec![(
                    ParamName::parse("title").unwrap(),
                    ArgSource::Input(ParamName::parse("title").unwrap()),
                )],
            };
            RunPlan::new(name.clone(), PlanDigest::of(b"d"), vec![step]).unwrap()
        })
    }
}

pub fn reference(text: &str) -> Reference {
    Reference::parse(text).unwrap()
}

pub fn act(workflow: &str, params: &[(&str, &str)]) -> Command {
    let params = params
        .iter()
        .map(|(n, v)| {
            (
                ParamName::parse(&if *n == "subject" {
                    (*n).to_owned()
                } else {
                    format!("input-{n}")
                })
                .unwrap(),
                fs_core_command::Param::Text((*v).to_owned()),
            )
        })
        .collect();
    let target = Target::Workflow {
        name: WorkflowName::parse(workflow).unwrap(),
    };
    Command::new(Mode::Act, target, params).unwrap()
}

/// The door of the test: mints the stamp of the connection it is asked for, for `who`.
pub struct Door {
    minter: Arc<Minter>,
    who: &'static str,
}

impl ActStamps for Door {
    fn for_act(&self, connection: &[u8; 16]) -> Option<Signed> {
        let ask = MintRequest {
            caller: reference(self.who),
            acting: Acting::Person,
            seat: None,
            delegated: None,
            audience: HostName::parse("host-x").unwrap(),
            audiences: vec![HostName::parse("host-x").unwrap()],
            home: None,
            principal: None,
            peer: peer(),
            connection: ConnectionId::from_bytes(*connection),
        };
        self.minter.mint(&ask, &Yes).ok()
    }
}

/// One real act: the client opens the connection, the door mints for that connection and for `who`, the host serves with the owner
/// `person:a`.
pub fn call(who: &'static str, command: &Command) -> (CommandAnswer, Arc<Seen>) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::set_permissions(
        dir.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let minter = Arc::new(
        Minter::new(
            DoorKey::create(dir.path()).unwrap(),
            Arc::new(Clock),
            Duration::from_secs(300),
            3,
        )
        .unwrap(),
    );
    let seen = Arc::new(Seen::default());
    let (mine, theirs) = link_pair().unwrap();
    let accepted: Accepted = accept_with_node(&same(), &mine).unwrap();
    let door = DoorClient::new(
        DoorKey::load(dir.path()).unwrap().public(),
        "host-x",
        Arc::new(Clock),
    );
    door.hear_epoch(&minter.announce_epoch().unwrap()).unwrap();
    let on_host = seen.clone();
    let host_minter = minter.clone();
    let key = DoorKey::load(dir.path()).unwrap();
    let server = std::thread::spawn(move || {
        let wire = ModuleWire::new(
            Mods {
                seen: on_host.clone(),
                key,
            },
            SocketDoor::new(door_socket(host_minter)),
        );
        let runner = Runner::new(wire, World(on_host.clone()), World(on_host));
        let handler = ActHandler::new(
            OwnerGate::of(reference("person:a")),
            PlanInputs(Table),
            RunStart::new(Table, Everything, &runner),
        );
        let mut stream = mine;
        let _ = serve_host(&mut stream, &accepted, &door, &handler, &Quiet);
    });
    let stream = Mutex::new(Some(theirs));
    let client = ActClient::new(|| Ok(stream.lock().unwrap().take().unwrap()));
    let answer = client.act(command, &Door { minter, who });
    server.join().unwrap();
    (answer, seen)
}

pub fn refusal_code(answer: &CommandAnswer) -> String {
    match answer {
        CommandAnswer::Refused(refusal) => refusal.code.as_text(),
        other => panic!("not a refusal: {other:?}"),
    }
}
