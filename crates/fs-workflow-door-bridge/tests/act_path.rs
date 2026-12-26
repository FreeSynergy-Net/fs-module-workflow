//! The whole Act path over real parts: a stamp minted by the door, a connection of the connector, the door client's check, the owner
//! gate, the handler, the runner; only the module a step calls, the plans and the run log are fakes.

#![cfg(unix)]

use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fs_core_command::{Command, CommandAnswer, Mode, ParamName, Target, WorkflowName};
use fs_core_connector::{Accepted, Audit, ConnectionFacts, PeerLookup, Signed, accept};
use fs_core_contract::names::HostName;
use fs_core_contract::{Acting, BootId, ConnectionId, PeerFacts, Ticks, TicksSource};
use fs_core_door_client::{DoorClient, serve_host};
use fs_core_door_service::{Decider, Declined, DoorKey, MintRequest, Minter};
use fs_core_os::PeerError;
use fs_core_value::{
    BasicValue as _, CheckedName as _, CommandWord, KindName, ModuleName, ObjectId, Reference,
};
use fs_workflow_act_client::{ActClient, ActStamps};
use fs_workflow_act_handler::ActHandler;
use fs_workflow_door_bridge::{OwnerGate, PlanInputs, Plans, RunStart};
use fs_workflow_runner::{
    ArgSource, CallStep, CommandDeclaration, CommandDeclarations, Link, LogRefused, PlanDigest,
    RunHeader, RunLog, RunPlan, RunState, Runner, StepRecord, Wire, WireError,
};

const RUN: &str = "0193a5c0-7d3e-7000-8000-0000000000aa";

struct Clock;

impl TicksSource for Clock {
    fn boot(&self) -> Option<BootId> {
        BootId::parse("boot-1").ok()
    }
    fn now(&self) -> Option<Ticks> {
        Some(Ticks::since_boot(Duration::from_secs(200)))
    }
}

struct Yes;

impl Decider for Yes {
    fn decide(&self, _ask: &MintRequest, _epoch: u64) -> Result<(), Declined> {
        Ok(())
    }
}

fn peer() -> PeerFacts {
    PeerFacts {
        uid: 1000,
        pid: 42,
        started: Ticks::since_boot(Duration::from_millis(5)),
    }
}

struct Same;

impl PeerLookup for Same {
    fn facts(&self, _socket: &UnixStream) -> Result<PeerFacts, PeerError> {
        Ok(peer())
    }
    fn same_user(&self, _peer: &PeerFacts) -> bool {
        true
    }
}

struct Quiet;

impl Audit for Quiet {
    fn refused(&self, _facts: &ConnectionFacts, _reason: &dyn std::fmt::Debug) {}
    fn declined(&self, _facts: &ConnectionFacts, _code: &str) {}
    fn dropped(&self, _facts: &ConnectionFacts, _why: &fs_core_connector::frame::FrameError) {}
}

type Params = Vec<(String, String)>;

/// What the fake module side and the fake log saw.
#[derive(Default)]
struct Seen {
    connected: Mutex<Vec<(String, String)>>,
    sent: Mutex<Vec<(String, Params)>>,
    headers: Mutex<Vec<RunHeader>>,
    steps: Mutex<Vec<(u32, RunState)>>,
}

struct World(Arc<Seen>);

struct Open(Arc<Seen>);

impl Wire for World {
    type Link = Open;
    fn connect(&self, module: &ModuleName, principal: &Reference) -> Result<Open, WireError> {
        self.0
            .connected
            .lock()
            .unwrap()
            .push((module.to_string(), principal.canonical()));
        Ok(Open(self.0.clone()))
    }
}

impl Link for Open {
    fn send(&self, command: &Command) -> Result<CommandAnswer, WireError> {
        let Target::Word { word, .. } = command.target() else {
            return Err(WireError("not-a-word"));
        };
        let params = command
            .params()
            .iter()
            .map(|(n, v)| (n.to_string(), v.clone()))
            .collect();
        self.0.sent.lock().unwrap().push((word.to_string(), params));
        Ok(CommandAnswer::Object(ObjectId::parse(RUN).unwrap()))
    }
}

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
        })
    }
}

struct Table;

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

fn reference(text: &str) -> Reference {
    Reference::parse(text).unwrap()
}

fn act(workflow: &str, params: &[(&str, &str)]) -> Command {
    let params = params
        .iter()
        .map(|(n, v)| (ParamName::parse(n).unwrap(), (*v).to_owned()))
        .collect();
    let target = Target::Workflow {
        name: WorkflowName::parse(workflow).unwrap(),
    };
    Command::new(Mode::Act, target, params).unwrap()
}

/// The door of the test: mints the stamp of the connection it is asked for, for `who`.
struct Door {
    minter: Minter,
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
fn call(who: &'static str, command: &Command) -> (CommandAnswer, Arc<Seen>) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::set_permissions(
        dir.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let minter = Minter::new(
        DoorKey::create(dir.path()).unwrap(),
        Arc::new(Clock),
        Duration::from_secs(300),
        3,
    )
    .unwrap();
    let seen = Arc::new(Seen::default());
    let (mine, theirs) = UnixStream::pair().unwrap();
    let accepted: Accepted = accept(&mine, &Same).unwrap();
    let door = DoorClient::new(
        DoorKey::load(dir.path()).unwrap().public(),
        "host-x",
        Arc::new(Clock),
    );
    door.hear_epoch(&minter.announce_epoch().unwrap()).unwrap();
    let on_host = seen.clone();
    let server = std::thread::spawn(move || {
        let runner = Runner::new(
            World(on_host.clone()),
            World(on_host.clone()),
            World(on_host),
        );
        let handler = ActHandler::new(
            OwnerGate::of(reference("person:a")),
            PlanInputs(Table),
            RunStart::new(Table, &runner),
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

fn refusal_code(answer: &CommandAnswer) -> String {
    match answer {
        CommandAnswer::Refused(refusal) => refusal.code.as_text(),
        other => panic!("not a refusal: {other:?}"),
    }
}

#[test]
fn the_owner_starts_a_workflow_and_the_run_is_an_object_the_module_was_called_for_the_owner() {
    let (answer, seen) = call(
        "person:a",
        &act("object.create.direct", &[("title", "Buy milk")]),
    );
    assert_eq!(answer, CommandAnswer::Object(ObjectId::parse(RUN).unwrap()));
    assert_eq!(
        *seen.connected.lock().unwrap(),
        [("tasks".to_owned(), "person:a".to_owned())]
    );
    assert_eq!(
        *seen.sent.lock().unwrap(),
        [(
            "create".to_owned(),
            vec![("title".to_owned(), "Buy milk".to_owned())]
        )]
    );
    assert_eq!(
        seen.headers.lock().unwrap()[0].initiator.canonical(),
        "person:a"
    );
    assert_eq!(*seen.steps.lock().unwrap(), [(1, RunState::Done)]);
}

#[test]
fn another_person_gets_the_one_refusal_and_nothing_starts() {
    let (answer, seen) = call("person:b", &act("object.create.direct", &[("title", "x")]));
    assert_eq!(refusal_code(&answer), "act-refused");
    assert!(seen.headers.lock().unwrap().is_empty());
    assert!(seen.sent.lock().unwrap().is_empty());
}

#[test]
fn an_input_the_workflow_does_not_declare_is_refused_before_any_run() {
    let (answer, seen) = call(
        "person:a",
        &act("object.create.direct", &[("title", "x"), ("color", "red")]),
    );
    assert_eq!(refusal_code(&answer), "input-undeclared");
    assert!(seen.headers.lock().unwrap().is_empty());
}

#[test]
fn a_workflow_nobody_knows_is_refused_as_missing() {
    let (answer, seen) = call("person:a", &act("object.no.such", &[]));
    assert_eq!(refusal_code(&answer), "workflow-missing");
    assert!(seen.sent.lock().unwrap().is_empty());
}
