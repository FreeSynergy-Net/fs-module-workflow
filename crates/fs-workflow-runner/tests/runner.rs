//! The smallest runner: checked whole before the first step, one connection per module for the call's principal (the stamp is the
//! connection's, never the runner's), the first refusal ends the run.

use std::cell::RefCell;
use std::rc::Rc;

use fs_core_command::{
    Command, CommandAnswer, ParamName, Refusal, RefusalCode, Target, WorkflowName,
};
use fs_core_value::{
    BasicValue as _, CheckedName as _, CommandWord, KindName, ModuleName, ObjectId, Reference,
};
use fs_workflow_act::ActStart;
use fs_workflow_runner::{
    ArgSource, CallStep, CommandDeclaration, CommandDeclarations, Link, LogRefused, Origin,
    PlanDigest, PlanError, RunHeader, RunLog, RunPlan, RunState, Runner, StartRefused, StepOutcome,
    StepRecord, Wire, WireError,
};

const SUBJECT: &str = "0193a5c0-7d3e-7000-8000-000000000001";

fn word(text: &str) -> CommandWord {
    CommandWord::parse(text).expect("a word")
}

fn param(text: &str) -> ParamName {
    ParamName::parse(text).expect("a name")
}

fn step(word_text: &str, args: Vec<(&str, ArgSource)>) -> CallStep {
    CallStep {
        module: ModuleName::parse("tasks").expect("a module"),
        word: word(word_text),
        args: args.into_iter().map(|(n, s)| (param(n), s)).collect(),
    }
}

fn plan(steps: Vec<CallStep>) -> RunPlan {
    RunPlan::new(
        WorkflowName::parse("object.create.direct").expect("a name"),
        PlanDigest::of(b"digest"),
        steps,
    )
    .expect("a plan")
}

fn start(inputs: &[(&str, &str)], subject: bool) -> ActStart {
    ActStart {
        workflow: WorkflowName::parse("object.create.direct").expect("a name"),
        subject: subject.then(|| ObjectId::parse(SUBJECT).expect("an id")),
        inputs: inputs
            .iter()
            .map(|(n, v)| (param(n), (*v).to_owned()))
            .collect(),
    }
}

struct Declared(&'static [&'static str]);

impl CommandDeclarations for Declared {
    fn declaration(&self, _module: &ModuleName, w: &CommandWord) -> Option<CommandDeclaration> {
        self.0.contains(&w.as_str()).then(|| CommandDeclaration {
            word: w.clone(),
            kind: KindName::parse("Task").expect("a kind"),
            activity: "Create".to_owned(),
        })
    }
}

#[derive(Default)]
struct Log {
    began: RefCell<Vec<RunHeader>>,
    steps: RefCell<Vec<(StepRecord, RunState)>>,
    refuse_begin: bool,
}

impl RunLog for Log {
    fn begin(&self, header: &RunHeader) -> Result<ObjectId, LogRefused> {
        if self.refuse_begin {
            return Err(LogRefused("log-refused"));
        }
        self.began.borrow_mut().push(header.clone());
        Ok(ObjectId::parse("0193a5c0-7d3e-7000-8000-0000000000aa").expect("an id"))
    }

    fn step_done(
        &self,
        _run: &ObjectId,
        record: &StepRecord,
        state: RunState,
    ) -> Result<(), LogRefused> {
        self.steps.borrow_mut().push((record.clone(), state));
        Ok(())
    }
}

/// A verified call: the person who gave the order.
struct Call(&'static str);

impl Origin for Call {
    fn principal(&self) -> Reference {
        Reference::parse(self.0).expect("a reference")
    }
}

/// What the host's connections saw, and how they answer: `Object` to every word except the ones in `refuse`; the ones in `drop` get
/// no answer; with `no_connection` the door gives none.
#[derive(Default)]
struct Shared {
    connected: RefCell<Vec<(String, String)>>,
    sent: RefCell<Vec<String>>,
    params: RefCell<Vec<Vec<(String, String)>>>,
    refuse: &'static [&'static str],
    drop: &'static [&'static str],
    no_connection: bool,
}

#[derive(Default)]
struct Line(Rc<Shared>);

impl Line {
    fn with(shared: Shared) -> Self {
        Self(Rc::new(shared))
    }

    fn seen(&self) -> &Shared {
        &self.0
    }
}

struct Open(Rc<Shared>);

impl Wire for Line {
    type Link = Open;

    fn connect(&self, module: &ModuleName, principal: &Reference) -> Result<Open, WireError> {
        if self.0.no_connection {
            return Err(WireError("no-connection"));
        }
        self.0
            .connected
            .borrow_mut()
            .push((module.to_string(), principal.canonical()));
        Ok(Open(self.0.clone()))
    }
}

impl Link for Open {
    fn send(&self, command: &Command) -> Result<CommandAnswer, WireError> {
        let Target::Word { word, .. } = command.target() else {
            panic!("a call step sends a word");
        };
        self.0.sent.borrow_mut().push(word.to_string());
        self.0.params.borrow_mut().push(
            command
                .params()
                .iter()
                .map(|(n, v)| (n.to_string(), v.clone()))
                .collect(),
        );
        if self.0.drop.contains(&word.as_str()) {
            return Err(WireError("wire-closed"));
        }
        if self.0.refuse.contains(&word.as_str()) {
            return Ok(CommandAnswer::Refused(Refusal {
                code: RefusalCode::WordUnknown,
                detail: None,
            }));
        }
        Ok(CommandAnswer::Object(
            ObjectId::parse(SUBJECT).expect("an id"),
        ))
    }
}

fn runner(line: Line, log: Log, words: &'static [&'static str]) -> Runner<Line, Log, Declared> {
    Runner::new(line, log, Declared(words))
}

const BOTH: &[&str] = &["create", "link"];

#[test]
fn a_one_step_flow_runs_and_the_run_is_the_header_object() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step(
        "create",
        vec![("title", ArgSource::Input(param("title")))],
    )]);
    let report = r
        .run(
            &Call("person:a"),
            &p,
            &start(&[("title", "Buy milk")], false),
        )
        .expect("runs");
    assert_eq!(report.state, RunState::Done);
    assert_eq!(
        report.run.to_string(),
        "0193a5c0-7d3e-7000-8000-0000000000aa"
    );
}

#[test]
fn the_wire_opens_one_connection_per_module_for_the_principal_of_the_call() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(r.wire().seen().sent.borrow().len(), 2);
    assert_eq!(
        *r.wire().seen().connected.borrow(),
        [("tasks".to_owned(), "person:a".to_owned())]
    );
}

#[test]
fn the_initiator_of_the_header_is_the_principal_of_the_call_and_nothing_else() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    r.run(&Call("person:b"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(r.log().began.borrow()[0].initiator.canonical(), "person:b");
    assert_eq!(r.wire().seen().connected.borrow()[0].1, "person:b");
}

#[test]
fn a_connection_the_door_does_not_give_ends_the_run_with_its_code() {
    let line = Line::with(Shared {
        no_connection: true,
        ..Shared::default()
    });
    let r = runner(line, Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    let report = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect("a run exists");
    assert_eq!(report.state, RunState::Refused);
    assert_eq!(
        r.log().steps.borrow()[0].0.outcome,
        StepOutcome::NotSent("no-connection")
    );
    assert!(r.wire().seen().sent.borrow().is_empty());
}

#[test]
fn two_steps_run_in_order_and_each_leaves_its_record() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(*r.wire().seen().sent.borrow(), ["create", "link"]);
    let steps = r.log().steps.borrow();
    assert_eq!(
        steps
            .iter()
            .map(|(rec, st)| (rec.position, *st))
            .collect::<Vec<_>>(),
        [(1, RunState::Running), (2, RunState::Done)]
    );
}

#[test]
fn a_refused_step_ends_the_run_and_nothing_after_it_is_sent() {
    let line = Line::with(Shared {
        refuse: &["create"],
        ..Shared::default()
    });
    let r = runner(line, Log::default(), BOTH);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    let report = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect("a run exists");
    assert_eq!(report.state, RunState::Refused);
    assert_eq!(r.wire().seen().sent.borrow().len(), 1);
    let steps = r.log().steps.borrow();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].1, RunState::Refused);
    assert!(matches!(
        steps[0].0.outcome,
        StepOutcome::Answered(CommandAnswer::Refused(_))
    ));
}

#[test]
fn a_wire_failure_is_a_refused_run_with_its_code() {
    let line = Line::with(Shared {
        drop: &["create"],
        ..Shared::default()
    });
    let r = runner(line, Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    let report = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect("a run exists");
    assert_eq!(report.state, RunState::Refused);
    assert_eq!(
        r.log().steps.borrow()[0].0.outcome,
        StepOutcome::NotSent("wire-closed")
    );
}

#[test]
fn an_input_the_start_did_not_give_refuses_before_any_header_or_step() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step(
        "create",
        vec![("title", ArgSource::Input(param("title")))],
    )]);
    let refused = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::InputMissing);
    assert!(r.log().began.borrow().is_empty());
    assert!(r.wire().seen().sent.borrow().is_empty());
}

#[test]
fn a_subject_the_start_did_not_name_refuses_before_any_header() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![("about", ArgSource::Subject)])]);
    let refused = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::SubjectMissing);
    assert!(r.log().began.borrow().is_empty());
}

#[test]
fn a_later_undeclared_word_refuses_the_whole_plan_before_the_first_step() {
    let r = runner(Line::default(), Log::default(), &["create"]);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    let refused = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::WordUndeclared);
    assert!(r.wire().seen().sent.borrow().is_empty());
    assert!(r.log().began.borrow().is_empty());
}

#[test]
fn a_log_that_refuses_the_header_sends_nothing() {
    let log = Log {
        refuse_begin: true,
        ..Log::default()
    };
    let r = runner(Line::default(), log, BOTH);
    let p = plan(vec![step("create", vec![])]);
    let refused = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::Log("log-refused"));
    assert!(r.wire().seen().sent.borrow().is_empty());
}

#[test]
fn the_header_names_the_workflow_the_digest_and_the_initiator() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    let began = r.log().began.borrow();
    assert_eq!(began[0].workflow.as_str(), "object.create.direct");
    assert_eq!(began[0].digest.as_bytes(), b"digest");
    assert_eq!(began[0].initiator.canonical(), "person:a");
}

#[test]
fn the_subject_and_inputs_reach_the_step_as_text() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step(
        "create",
        vec![
            ("about", ArgSource::Subject),
            ("note", ArgSource::Literal("x".into())),
        ],
    )]);
    r.run(&Call("person:a"), &p, &start(&[], true))
        .expect("runs");
    assert_eq!(
        r.wire().seen().params.borrow()[0],
        [
            ("about".to_owned(), SUBJECT.to_owned()),
            ("note".to_owned(), "x".to_owned())
        ]
    );
}

#[test]
fn a_plan_has_between_one_and_sixteen_steps() {
    let digest = PlanDigest::of(b"d");
    let name = WorkflowName::parse("a.b").expect("a name");
    assert_eq!(
        RunPlan::new(name.clone(), digest.clone(), vec![]),
        Err(PlanError::Empty)
    );
    let many = vec![step("create", vec![]); 17];
    assert_eq!(RunPlan::new(name, digest, many), Err(PlanError::TooLong));
}
