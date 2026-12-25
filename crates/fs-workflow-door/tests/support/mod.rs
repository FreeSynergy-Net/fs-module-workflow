//! Shared helpers of the door rows: a real `Ports`, the seats, the shipped flows (Serverless Workflow fixtures), the links that apply everything.
#![allow(dead_code, unused_imports)]

use std::fs;
use std::path::Path;
use std::rc::Rc;

use fs_kernel_interfaces::module::{
    Actor, Applied, CommandFacts, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_kernel_interfaces::object::{
    Budget, Command, Dispatch, Frame, KindName, Node, Permit, Permits, ProfileRef, Reply, STEPS,
    TreeAsk,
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

/// The nine shipped flows in the Serverless Workflow form, the form the install path reads today (`shipped_from_dir`, `*.yaml`). The
/// package ships them as short TOML (`workflows/*.toml`); the rows of `fs-workflow-short` prove both give the same plan and digest.
pub const WORKFLOWS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fs-workflow-short/tests/fixtures/serverless-workflow"
);

/// Every profile is this permit: it lists `run.start` and some steps.
pub struct Everything;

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

/// The workflow objects are the Serverless Workflow fixtures of the nine shipped flows (a `WorkflowSource` serves a `Workflow`, which the
/// short form does not build yet).
pub struct Files;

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
pub struct Applies;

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

pub struct AppliesLinks;

impl RunLinks for AppliesLinks {
    fn link(&self, _: Rc<Run>) -> Box<dyn Dispatch + '_> {
        Box::new(Applies)
    }
}

/// One connection: a door, its seat, and what the adapter needs.
pub struct Connection {
    pub ports: Ports,
    pub seat: Seat,
    pub owners: OwnerTable,
    pub tasks: TaskRegistry,
    pub targets: CallTargets,
}

/// The declaration of the module that owns the bound word `object.update`; `human_only` is the word's own fact.
pub fn bound_word(human_only: bool) -> Declaration {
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

pub fn connection(actor: Actor, human_only: bool) -> Connection {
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
pub fn targets() -> CallTargets {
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
    pub fn runner(&self) -> DoorRunner<'_> {
        DoorRunner::new(
            &self.ports,
            &self.seat,
            &self.owners,
            &Files,
            &AppliesLinks,
            &self.tasks,
            &self.targets,
            Budget::of([(STEPS, 20)]),
            &|| Utc::from_millis(0),
        )
    }
}

#[allow(clippy::needless_pass_by_value)] // the kit hands the seat by value
pub fn make(seat: fs_workflow_client::Seat) -> Connection {
    // The door knows two actors: a person, and a bot (an AI and a module seat are bots, narrowed or attested by the host).
    connection(
        match seat {
            fs_workflow_client::Seat::Person => Actor::Person,
            _ => Actor::Bot,
        },
        true,
    )
}

pub fn ask(name: &str) -> StartRequest {
    StartRequest::new(fs_workflow_client::WorkflowName::parse(name).expect("a name"))
}
