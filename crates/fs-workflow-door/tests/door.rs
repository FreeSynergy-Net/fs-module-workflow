//! The real adapter runs the SAME kit rows as the fake runner (`fs_workflow_client::kit_run`), over a real `Ports`.

use std::fs;
use std::path::Path;
use std::rc::Rc;

use fs_kernel_interfaces::module::{
    Actor, Applied, CommandFacts, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_kernel_interfaces::object::{
    Budget, Command, Dispatch, KindName, Node, Permit, Permits, ProfileRef, Reply, STEPS, TreeAsk,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::{CommandKey, Utc};
use fs_kernel_way::Caller;
use fs_rpc::{FixedActor, FixedPerson, Ports, Run, START_COMMAND, Seat};
use fs_workflow::Workflow;
use fs_workflow_client::{RunInput, RunReport, RunWorkflow, StartRequest, kit_run};
use fs_workflow_door::{DoorRunner, OwnerTable, RunLinks, WordOwners};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::fake::AskTarget;
use fs_workflow_run::{
    Answer, CallTarget, CallTargets, CommandTarget, OperatorTarget, Reading, Sort, TaskRegistry,
    WorkflowSource, namespaces,
};

const WORKFLOWS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../workflows");

/// Every profile is this permit: it lists `run.start` and some steps.
struct Everything;

impl Permits for Everything {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let keys = [START_COMMAND, "object.update"]
            .into_iter()
            .filter_map(|key| CommandKey::parse(key).ok());
        Box::pin(std::future::ready(Permit::of(
            keys,
            Vec::new(),
            Budget::of([(STEPS, 100)]),
        )))
    }
}

/// The workflow objects are the YAML files of the module.
struct Files;

impl WorkflowSource for Files {
    fn workflow<'a>(
        &'a self,
        name: &'a fs_kernel_types::WorkflowName,
    ) -> Reading<'a, Option<Workflow>> {
        let path = Path::new(WORKFLOWS).join(format!("{}.yaml", name.as_str()));
        let found = fs::read_to_string(path).ok().map(|text| {
            Walker
                .walk(&text, name.as_str())
                .expect("a workflow")
                .workflow
        });
        Box::pin(std::future::ready(Ok(found)))
    }
}

/// A link that applies everything.
struct Applies;

impl Dispatch for Applies {
    fn send(&self, _: Command) -> Reply<'_, Applied> {
        Box::pin(async { Ok(Applied::default()) })
    }
    fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "page")) })
    }
    fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "tree")) })
    }
}

struct AppliesLinks;

impl RunLinks for AppliesLinks {
    fn link(&self, _: Rc<Run>) -> Box<dyn Dispatch + '_> {
        Box::new(Applies)
    }
}

/// One connection: a door, its seat, and what the adapter needs.
struct Connection {
    ports: Ports,
    seat: Seat,
    owners: OwnerTable,
    tasks: TaskRegistry,
    targets: CallTargets,
}

/// The declaration of the module that owns the bound word `object.update`; `human_only` is the word's own fact.
fn bound_word(human_only: bool) -> Declaration {
    let facts = CommandFacts::new(
        CommandKey::parse("object.update").expect("a key"),
        KindName::parse("Object").expect("a kind"),
        "Update",
    );
    let facts = if human_only {
        facts.for_people_only()
    } else {
        facts
    };
    Declaration::of(vec![facts]).expect("a declaration")
}

fn connection(actor: Actor, human_only: bool) -> Connection {
    let ports = Ports::new(
        FixedActor(actor),
        FixedPerson(person("urn:uuid:018f0000-0000-7000-8000-000000000001")),
    )
    .with_permits(Everything);
    let seat = ports.seat(&Caller::in_process(), None).expect("a seat");
    Connection {
        ports,
        seat,
        owners: OwnerTable::default().owning("Object", bound_word(human_only)),
        tasks: TaskRegistry::standard(),
        targets: targets(),
    }
}

/// The call targets of the namespaces: `workflow.update` (the command of `object.update.direct`) on `fs`; every call is answered by
/// the link.
fn targets() -> CallTargets {
    let declaration = || {
        Declaration::of(vec![CommandFacts::new(
            CommandKey::parse("workflow.update").expect("a key"),
            KindName::parse("Workflow").expect("a kind"),
            "Update",
        )])
        .expect("a declaration")
    };
    let mut targets = CallTargets::new();
    for namespace in namespaces() {
        let target: Box<dyn CallTarget> = match namespace.sort {
            Sort::Command => {
                Box::new(CommandTarget::new(namespace.key, declaration()).for_subject("workflow"))
            }
            Sort::Operator => Box::new(OperatorTarget::new(
                namespace.key,
                Box::new(AskTarget(Answer::Yes)),
            )),
        };
        targets.register(target).expect("distinct");
    }
    targets
}

impl RunWorkflow for Connection {
    async fn run(
        &self,
        request: &StartRequest,
        input: &RunInput,
        within: Option<&fs_workflow_client::RunHandle>,
    ) -> RunReport {
        self.runner().run(request, input, within).await
    }

    async fn may_run(
        &self,
        request: &StartRequest,
        within: Option<&fs_workflow_client::RunHandle>,
    ) -> Result<(), fs_workflow_client::Refused> {
        self.runner().may_run(request, within).await
    }
}

impl Connection {
    fn runner(&self) -> DoorRunner<'_> {
        DoorRunner {
            ports: &self.ports,
            seat: &self.seat,
            owners: &self.owners,
            source: &Files,
            links: &AppliesLinks,
            tasks: &self.tasks,
            targets: &self.targets,
            budget: Budget::of([(STEPS, 20)]),
            now: &|| Utc::from_millis(0),
        }
    }
}

#[allow(clippy::needless_pass_by_value)] // the kit hands the seat by value
fn make(seat: fs_workflow_client::Seat) -> Connection {
    // The door knows two actors: a person, and a bot (an AI and a module seat are bots, narrowed or attested by the host).
    connection(
        match seat {
            fs_workflow_client::Seat::Person => Actor::Person,
            _ => Actor::Bot,
        },
        true,
    )
}

#[test]
fn a_seat_the_door_refuses_gets_forbidden() {
    futures_executor::block_on(kit_run::a_seat_the_door_refuses_gets_forbidden(make));
}

#[test]
fn a_person_is_not_refused_by_the_door() {
    futures_executor::block_on(kit_run::a_person_is_not_refused_by_the_door(make));
}

#[test]
fn may_run_agrees_with_the_run() {
    futures_executor::block_on(kit_run::may_run_agrees_with_the_run(make));
}

#[test]
fn a_forged_handle_is_refused_as_unknown_run() {
    futures_executor::block_on(kit_run::a_forged_handle_is_refused_as_unknown_run(make));
}

fn ask(name: &str) -> StartRequest {
    StartRequest::new(fs_workflow_client::WorkflowName::parse(name).expect("a name"))
}

/// A person's run of a data workflow goes through the door and the runner and ends `done`.
#[test]
fn a_person_runs_a_data_workflow_to_the_end() {
    let c = make(fs_workflow_client::Seat::Person);
    let report =
        futures_executor::block_on(c.run(&ask("object.update.direct"), &RunInput::none(), None));
    assert_eq!(report, done());
}

fn done() -> RunReport {
    RunReport::Done {
        result: None,
        code: fs_kernel_types::CommandWord::parse("done").expect("a word"),
    }
}

/// A workflow that does not exist is `not-found`, never a silent skip and never a run.
#[test]
fn a_missing_workflow_is_not_found() {
    let c = make(fs_workflow_client::Seat::Person);
    let report =
        futures_executor::block_on(c.run(&ask("no.such.workflow"), &RunInput::none(), None));
    assert!(matches!(report, RunReport::Refused { code, .. } if code.as_str() == "not-found"));
}

/// The start rule is the bound word's DATA: the door's answer for a bot differs by the word's own `human_only` fact (the open word
/// goes on to the profile of the seat, the human-only word stops at `human-only`); no seat class is named in this crate.
#[test]
fn the_word_s_own_fact_decides_for_a_bot() {
    let why = |human_only: bool| {
        let c = connection(Actor::Bot, human_only);
        let declared = c
            .owners
            .declaration_of(&KindName::parse("Object").expect("a kind"))
            .expect("an owner");
        let refusal = futures_executor::block_on(c.ports.clears_declared(
            &c.seat,
            declared,
            "object.update",
            Utc::from_millis(0),
        ))
        .expect_err("a bot has no profile here");
        format!("{refusal:?}")
    };
    assert!(why(true).contains("human-only"), "{}", why(true));
    assert!(!why(false).contains("human-only"), "{}", why(false));
}

/// A person is cleared by a word that lists a person, human-only or not; a workflow without a binding is refused.
#[test]
fn a_person_clears_both_kinds_of_word() {
    for human_only in [false, true] {
        let c = connection(Actor::Person, human_only);
        assert_eq!(
            futures_executor::block_on(c.runner().may_run(&ask("object.update.direct"), None)),
            Ok(())
        );
    }
}

/// Interim (M3): a non-person ROOT seat is refused by the runner itself, in `may_run` and in `run`, whatever the word says (open or
/// human-only), until the run's profile is proven a subset of the starter's rights.
#[test]
fn a_bot_root_seat_is_refused_by_the_runner_for_every_word() {
    for human_only in [false, true] {
        let c = connection(Actor::Bot, human_only);
        let request = ask("object.update.direct");
        assert_eq!(
            futures_executor::block_on(c.runner().may_run(&request, None)),
            Err(fs_workflow_client::Refused::Forbidden("no-profile"))
        );
        let report = futures_executor::block_on(c.runner().run(&request, &RunInput::none(), None));
        assert!(matches!(report, RunReport::Refused { code, .. } if code.as_str() == "forbidden"));
    }
}
