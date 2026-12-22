//! The real adapter runs the SAME kit rows as the fake runner (`fs_workflow_client::kit_run`), over a real `Ports`.

use std::fs;
use std::path::Path;
use std::rc::Rc;

use fs_interfaces::module::{
    Actor, Applied, CommandFacts, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_interfaces::object::{
    Budget, Command, Dispatch, KindName, Node, Permit, Permits, ProfileRef, Reply, STEPS, TreeAsk,
};
use fs_interfaces::owner::fake::person;
use fs_kernel_types::CheckedName as _;
use fs_rpc::{Caller, FixedActor, FixedPerson, Ports, Run, START_COMMAND, Seat};
use fs_types::{BasicValue as _, CommandKey, Utc};
use fs_workflow::Workflow;
use fs_workflow_client::{RunInput, RunReport, RunWorkflow, StartRequest, kit_run};
use fs_workflow_door::{DoorRunner, RunLinks};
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
        let keys = CommandKey::parse(START_COMMAND).into_iter();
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
    tasks: TaskRegistry,
    targets: CallTargets,
}

fn connection(actor: Actor) -> Connection {
    let ports = Ports::new(
        FixedActor(actor),
        FixedPerson(person("urn:uuid:018f0000-0000-7000-8000-000000000001")),
    )
    .with_permits(Everything);
    let seat = ports.seat(&Caller::new("kit", None), None).expect("a seat");
    Connection {
        ports,
        seat,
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
    connection(match seat {
        fs_workflow_client::Seat::Person => Actor::Person,
        _ => Actor::Bot,
    })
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

/// The profile comes from the workflow object; one that names none asks for the shipped default.
#[test]
fn a_workflow_without_a_profile_asks_for_the_default() {
    let workflow =
        futures_executor::block_on(Files.workflow(
            &fs_kernel_types::WorkflowName::parse("object.update.direct").expect("a name"),
        ))
        .expect("readable")
        .expect("there");
    let profile = fs_workflow_door::profile_of(&workflow).expect("a profile");
    assert_eq!(profile, ProfileRef::named("default").expect("a name"));
}

/// Fail closed: a foreign part that does not parse refuses the profile; it is never skipped into the default.
#[test]
fn a_part_that_does_not_parse_refuses_and_never_defaults() {
    use fs_workflow::{Foreign, Workflow};
    let mut workflow: Workflow =
        futures_executor::block_on(Files.workflow(
            &fs_kernel_types::WorkflowName::parse("object.update.direct").expect("a name"),
        ))
        .expect("readable")
        .expect("there");
    let model = workflow.foreign[0].clone();
    workflow.foreign.push(Foreign::new(
        model.format().clone(),
        fs_types::MultilineText::parse("document: [unclosed").expect("a text"),
        model.reason().clone(),
    ));
    let refused = fs_workflow_door::profile_of(&workflow).expect_err("a bad part refuses");
    assert_eq!(refused.detail(), "bad-profile");
}
