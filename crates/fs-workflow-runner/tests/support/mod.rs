//! The fakes and builders of the runner rows: a log, a wire of connections, a verified call and the declared words.

#![allow(dead_code)]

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
    ArgSource, CallStep, CommandDeclaration, CommandDeclarations, InitiatorKind, Link, LogRefused,
    Origin, PlanDigest, RunHeader, RunLog, RunPlan, RunState, Runner, StepRecord, Wire, WireError,
};

pub const SUBJECT: &str = "0193a5c0-7d3e-7000-8000-000000000001";

pub fn word(text: &str) -> CommandWord {
    CommandWord::parse(text).expect("a word")
}

pub fn param(text: &str) -> ParamName {
    ParamName::parse(text).expect("a name")
}

pub fn step(word_text: &str, args: Vec<(&str, ArgSource)>) -> CallStep {
    CallStep {
        module: ModuleName::parse("tasks").expect("a module"),
        word: word(word_text),
        args: args.into_iter().map(|(n, s)| (param(n), s)).collect(),
    }
}

pub fn plan(steps: Vec<CallStep>) -> RunPlan {
    RunPlan::new(
        WorkflowName::parse("object.create.direct").expect("a name"),
        PlanDigest::of(b"digest"),
        steps,
    )
    .expect("a plan")
}

pub fn start(inputs: &[(&str, &str)], subject: bool) -> ActStart {
    ActStart {
        workflow: WorkflowName::parse("object.create.direct").expect("a name"),
        subject: subject.then(|| ObjectId::parse(SUBJECT).expect("an id")),
        inputs: inputs
            .iter()
            .map(|(n, v)| (param(n), (*v).to_owned()))
            .collect(),
        via: None,
    }
}

pub struct Declared(pub &'static [&'static str]);

impl CommandDeclarations for Declared {
    fn declaration(&self, _module: &ModuleName, w: &CommandWord) -> Option<CommandDeclaration> {
        self.0.contains(&w.as_str()).then(|| CommandDeclaration {
            word: w.clone(),
            kind: KindName::parse("Task").expect("a kind"),
            activity: "Create".to_owned(),
            outcome: false,
            human_only: false,
            ai_forbidden: false,
        })
    }
}

#[derive(Default)]
pub struct Log {
    pub began: RefCell<Vec<RunHeader>>,
    pub steps: RefCell<Vec<(StepRecord, RunState)>>,
    pub refuse_begin: bool,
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
pub struct Call(pub &'static str);

impl Origin for Call {
    fn principal(&self) -> Reference {
        Reference::parse(self.0).expect("a reference")
    }

    fn kind(&self) -> InitiatorKind {
        InitiatorKind::Person
    }
}

/// What the host's connections saw, and how they answer: `Object` to every word except the ones in `refuse`; the ones in `drop` get
/// no answer; with `no_connection` the door gives none.
#[derive(Default)]
pub struct Shared {
    pub connected: RefCell<Vec<(String, String)>>,
    pub runs: RefCell<Vec<String>>,
    pub sent: RefCell<Vec<String>>,
    pub params: RefCell<Vec<Vec<(String, String)>>>,
    pub refuse: &'static [&'static str],
    pub drop: &'static [&'static str],
    pub no_connection: bool,
    /// Words that answer an output value of this kind (the text is `value-text`) instead of an object id.
    pub outputs: &'static [(&'static str, fs_core_value::BasicType)],
}

#[derive(Default)]
pub struct Line(pub Rc<Shared>);

impl Line {
    pub fn with(shared: Shared) -> Self {
        Self(Rc::new(shared))
    }

    pub fn seen(&self) -> &Shared {
        &self.0
    }
}

pub struct Open(pub Rc<Shared>);

impl Wire<Call> for Line {
    type Link = Open;

    fn connect(
        &self,
        module: &ModuleName,
        run: &Reference,
        origin: &Call,
    ) -> Result<Open, WireError> {
        if self.0.no_connection {
            return Err(WireError("no-connection"));
        }
        self.0
            .connected
            .borrow_mut()
            .push((module.to_string(), origin.principal().canonical()));
        self.0.runs.borrow_mut().push(run.canonical());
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
                .map(|(n, v)| match v {
                    fs_core_command::Param::Text(text) => (n.to_string(), text.clone()),
                    fs_core_command::Param::List(_) => panic!("a call step sends texts"),
                })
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
        if let Some((_, kind)) = self.0.outputs.iter().find(|(w, _)| *w == word.as_str()) {
            return Ok(CommandAnswer::Output(
                fs_core_command::AnswerValue::new(*kind, "value-text").expect("a value"),
            ));
        }
        Ok(CommandAnswer::Object(
            ObjectId::parse(SUBJECT).expect("an id"),
        ))
    }
}

pub fn runner(line: Line, log: Log, words: &'static [&'static str]) -> Runner<Line, Log, Declared> {
    Runner::new(line, log, Declared(words))
}

pub const BOTH: &[&str] = &["create", "link"];
