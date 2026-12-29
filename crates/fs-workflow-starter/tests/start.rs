//! The starter runs ANY workflow named in the start from its rows: the rows of `new-task` (one call step, the title from the input),
//! an unknown name, rows that do not read as a plain sequence, and a step that is refused.

use std::cell::RefCell;

use fs_core_command::{
    Command, CommandAnswer, Param, ParamName, Refusal, RefusalCode, Target, WorkflowName,
};
use fs_core_value::{
    BasicValue as _, CheckedName as _, CommandWord, ContextRef, KindName, ModuleName, ObjectId,
    Reference,
};
use fs_workflow_act::ActStart;
use fs_workflow_act_handler::{StartRefused, Starter};
use fs_workflow_runner::{
    ArgumentRow, CommandDeclaration, CommandDeclarations, FlowRow, InitiatorKind, Link, LogRefused,
    Origin, PlanRows, RunHeader, RunLog, RunState, Runner, SourceRow, StepOutcome, StepRecord,
    StepRow, Wire, WireError,
};
use fs_workflow_starter::{RowsUnreadable, RunStarter, WorkflowRows};

const TASK: &str = "0193a5c0-7d3e-7000-8000-0000000000bb";
const RUN: &str = "0193a5c0-7d3e-7000-8000-0000000000aa";

fn rows_of(name: &str, word: &str) -> PlanRows {
    PlanRows {
        name: WorkflowName::parse(name).unwrap(),
        program: None,
        kind: None,
        word: None,
        variant: None,
        steps: vec![StepRow {
            id: "create".to_owned(),
            task: "call".to_owned(),
            module: Some(ModuleName::parse("tasks").unwrap()),
            word: Some(CommandWord::parse(word).unwrap()),
            flow: FlowRow::End,
            operator: None,
            seat: None,
        }],
        arguments: vec![ArgumentRow {
            step: "create".to_owned(),
            name: ParamName::parse("title").unwrap(),
            source: SourceRow::Context(ContextRef::parse(".input.title").unwrap()),
        }],
        cases: Vec::new(),
        tests: Vec::new(),
        members: 0,
        unread: Vec::new(),
    }
}

/// The host: two workflows, one that is a plain sequence and one with a case row (not runnable by this runner), and a broken store.
struct Host {
    broken: bool,
}

impl WorkflowRows for Host {
    fn rows(&self, name: &WorkflowName) -> Result<Option<PlanRows>, RowsUnreadable> {
        if self.broken {
            return Err(RowsUnreadable("rows-unreadable"));
        }
        Ok(match name.as_str() {
            "new-task" => Some(rows_of("new-task", "create")),
            "refused-task" => Some(rows_of("refused-task", "refuse")),
            "branching" => {
                let mut rows = rows_of("branching", "create");
                rows.members = 1;
                Some(rows)
            }
            _ => None,
        })
    }
}

struct Person;

impl Origin for Person {
    fn principal(&self) -> Reference {
        Reference::parse("person:a").unwrap()
    }

    fn kind(&self) -> InitiatorKind {
        InitiatorKind::Person
    }
}

/// A command sent: the word and its text parameters.
type Sent = (String, Vec<(String, String)>);

#[derive(Default)]
struct World {
    sent: RefCell<Vec<Sent>>,
    steps: RefCell<Vec<StepRecord>>,
    headers: RefCell<Vec<RunHeader>>,
}

impl CommandDeclarations for &World {
    fn declaration(&self, _module: &ModuleName, word: &CommandWord) -> Option<CommandDeclaration> {
        Some(CommandDeclaration {
            word: word.clone(),
            kind: KindName::parse("Task").ok()?,
            activity: "Create".to_owned(),
            outcome: false,
            human_only: false,
            ai_forbidden: false,
        })
    }
}

impl RunLog for &World {
    fn begin(&self, header: &RunHeader) -> Result<ObjectId, LogRefused> {
        self.headers.borrow_mut().push(header.clone());
        ObjectId::parse(RUN).map_err(|_| LogRefused("bad-id"))
    }

    fn step_done(
        &self,
        _run: &ObjectId,
        record: &StepRecord,
        _state: RunState,
    ) -> Result<(), LogRefused> {
        self.steps.borrow_mut().push(record.clone());
        Ok(())
    }
}

struct Open<'a>(&'a World);

impl<'a> Wire<Person> for &'a World {
    type Link = Open<'a>;

    fn connect(
        &self,
        _module: &ModuleName,
        _run: &Reference,
        _origin: &Person,
    ) -> Result<Open<'a>, WireError> {
        Ok(Open(self))
    }
}

impl Link for Open<'_> {
    fn send(&self, command: &Command) -> Result<CommandAnswer, WireError> {
        let Target::Word { word, .. } = command.target() else {
            return Err(WireError("not-a-word"));
        };
        let params = command
            .params()
            .iter()
            .filter_map(|(name, value)| match value {
                Param::Text(text) => Some((name.to_string(), text.clone())),
                Param::List(_) => None,
            })
            .collect();
        self.0.sent.borrow_mut().push((word.to_string(), params));
        if word.as_str() == "refuse" {
            return Ok(CommandAnswer::Refused(Refusal {
                code: RefusalCode::WordUnknown,
                detail: None,
            }));
        }
        ObjectId::parse(TASK)
            .map(CommandAnswer::Object)
            .map_err(|_| WireError("bad-id"))
    }
}

fn start(workflow: &str, title: Option<&str>) -> ActStart {
    ActStart {
        workflow: WorkflowName::parse(workflow).unwrap(),
        subject: None,
        inputs: title
            .map(|text| vec![(ParamName::parse("title").unwrap(), text.to_owned())])
            .unwrap_or_default(),
        via: None,
    }
}

fn starter(world: &World, broken: bool) -> RunStarter<Host, &World, &World, &World> {
    RunStarter::new(Host { broken }, Runner::new(world, world, world))
}

#[test]
fn a_named_workflow_runs_from_its_rows_and_the_answer_is_the_run() {
    let world = World::default();
    let run = starter(&world, false)
        .start(&Person, &start("new-task", Some("Buy milk")))
        .expect("started");
    assert_eq!(run.to_string(), RUN);
    assert_eq!(
        *world.sent.borrow(),
        [(
            "create".to_owned(),
            vec![("title".to_owned(), "Buy milk".to_owned())]
        )]
    );
    assert_eq!(world.headers.borrow()[0].workflow.as_str(), "new-task");
    assert_eq!(world.headers.borrow()[0].initiator.canonical(), "person:a");
    assert!(matches!(
        world.steps.borrow()[0].outcome,
        StepOutcome::Answered(CommandAnswer::Object(_))
    ));
}

#[test]
fn an_unknown_workflow_and_unreadable_rows_start_nothing() {
    let world = World::default();
    assert_eq!(
        starter(&world, false)
            .start(&Person, &start("nowhere", None))
            .err(),
        Some(StartRefused("workflow-unknown"))
    );
    assert_eq!(
        starter(&world, true)
            .start(&Person, &start("new-task", Some("x")))
            .err(),
        Some(StartRefused("rows-unreadable"))
    );
    assert!(world.sent.borrow().is_empty() && world.headers.borrow().is_empty());
}

#[test]
fn rows_the_runner_does_not_run_are_refused_by_name_before_anything_is_sent() {
    let world = World::default();
    assert_eq!(
        starter(&world, false)
            .start(&Person, &start("branching", Some("x")))
            .err(),
        Some(StartRefused("plan-flow"))
    );
    assert!(world.sent.borrow().is_empty() && world.headers.borrow().is_empty());
}

#[test]
fn a_missing_input_is_refused_before_a_run_exists() {
    let world = World::default();
    assert_eq!(
        starter(&world, false)
            .start(&Person, &start("new-task", None))
            .err(),
        Some(StartRefused("input-missing"))
    );
    assert!(world.headers.borrow().is_empty());
}

#[test]
fn a_refused_step_still_leaves_a_run_with_its_record() {
    let world = World::default();
    let run = starter(&world, false)
        .start(&Person, &start("refused-task", Some("x")))
        .expect("the run exists");
    assert_eq!(run.to_string(), RUN);
    assert!(matches!(
        world.steps.borrow()[0].outcome,
        StepOutcome::Answered(CommandAnswer::Refused(_))
    ));
}
