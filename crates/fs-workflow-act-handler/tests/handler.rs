//! The Act handler: the gate first, then the command, then the start; the answer is `Object(run id)` or one stable refusal.

use std::cell::RefCell;

use fs_core_command::{
    Command, CommandAnswer, Mode, ParamName, RefusalCode, Target, WorkflowName, decode_answer,
    encode,
};
use fs_core_connector::{Answer, Handler};
use fs_core_value::{BasicValue as _, CheckedName as _, CommandWord, ModuleName, ObjectId};
use fs_workflow_act::{ActStart, DeclaredInput};
use fs_workflow_act_handler::{ActHandler, Gate, StartRefused, Starter, Workflows};

const RUN: &str = "0193a5c0-7d3e-7000-8000-0000000000aa";

struct Call {
    owner: bool,
}

struct OwnerOnly;

impl Gate<Call> for OwnerOnly {
    fn admits(&self, call: &Call) -> Result<(), &'static str> {
        if call.owner { Ok(()) } else { Err("not-owner") }
    }
}

struct Known;

impl Workflows for Known {
    fn declared_inputs(&self, name: &WorkflowName) -> Option<Vec<DeclaredInput>> {
        (name.as_str() == "object.delete.direct").then(|| {
            vec![DeclaredInput::required(
                ParamName::parse("subject").expect("a name"),
            )]
        })
    }

    fn workflow_for_word(&self, module: &ModuleName, word: &CommandWord) -> Option<WorkflowName> {
        (module.as_str() == "objects" && word.as_str() == "delete")
            .then(|| WorkflowName::parse("object.delete.direct").expect("a workflow"))
    }
}

#[derive(Default)]
struct Starts {
    seen: RefCell<Vec<String>>,
    refuse: Option<&'static str>,
}

impl Starter<Call> for Starts {
    fn start(&self, _by: &Call, what: &ActStart) -> Result<ObjectId, StartRefused> {
        self.seen.borrow_mut().push(what.workflow.to_string());
        match self.refuse {
            Some(code) => Err(StartRefused(code)),
            None => Ok(ObjectId::parse(RUN).expect("an id")),
        }
    }
}

fn wire(mode: Mode, name: &str, params: &[(&str, &str)]) -> Vec<u8> {
    let params = params
        .iter()
        .map(|(n, v)| {
            (
                ParamName::parse(&if *n == "subject" {
                    (*n).to_owned()
                } else {
                    format!("input-{n}")
                })
                .expect("a name"),
                fs_core_command::Param::Text((*v).to_owned()),
            )
        })
        .collect();
    let target = Target::Workflow {
        name: WorkflowName::parse(name).expect("a workflow"),
    };
    encode(&Command::new(mode, target, params).expect("a command")).expect("bytes")
}

fn answer_of(answer: Answer) -> CommandAnswer {
    match answer {
        Answer::Body(bytes) => decode_answer(&bytes).expect("an answer"),
        Answer::Refused(code) => panic!("refused at the door: {code}"),
    }
}

fn code_of(answer: Answer) -> String {
    match answer_of(answer) {
        CommandAnswer::Refused(refusal) => refusal.code.as_text(),
        other => panic!("not a refusal: {other:?}"),
    }
}

fn handler(starts: Starts) -> ActHandler<OwnerOnly, Known, Starts> {
    ActHandler::new(OwnerOnly, Known, starts)
}

const SUBJECT: &str = "0193a5c0-7d3e-7000-8000-000000000001";

#[test]
fn the_owner_starts_a_run_and_gets_its_id() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Act, "object.delete.direct", &[("subject", SUBJECT)]);
    let got = answer_of(host.handle(&Call { owner: true }, &bytes));
    assert_eq!(
        got,
        CommandAnswer::Object(ObjectId::parse(RUN).expect("id"))
    );
}

#[test]
fn a_caller_who_is_not_the_owner_is_stopped_before_the_bytes_are_read() {
    let host = handler(Starts::default());
    let answer = host.handle(&Call { owner: false }, b"garbage");
    assert_eq!(answer, Answer::Refused("not-owner"));
}

#[test]
fn nothing_starts_when_the_gate_refuses() {
    let starts = Starts::default();
    let host = handler(starts);
    let bytes = wire(Mode::Act, "object.delete.direct", &[("subject", SUBJECT)]);
    let _ = host.handle(&Call { owner: false }, &bytes);
    assert!(host.starter().seen.borrow().is_empty());
}

#[test]
fn bytes_that_are_no_command_refuse_with_the_format_syntax_code() {
    let host = handler(Starts::default());
    let code = code_of(host.handle(&Call { owner: true }, b"nonsense"));
    assert_eq!(code, "fs-command-syntax");
}

#[test]
fn a_render_is_a_word_unknown_here() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Render, "object.delete.direct", &[]);
    assert_eq!(
        code_of(host.handle(&Call { owner: true }, &bytes)),
        RefusalCode::WordUnknown.as_text()
    );
}

#[test]
fn an_unknown_workflow_is_refused_and_starts_nothing() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Act, "object.no.such", &[]);
    assert_eq!(
        code_of(host.handle(&Call { owner: true }, &bytes)),
        "workflow-missing"
    );
    assert!(host.starter().seen.borrow().is_empty());
}

#[test]
fn a_missing_required_input_is_refused_before_a_run_exists() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Act, "object.delete.direct", &[]);
    assert_eq!(
        code_of(host.handle(&Call { owner: true }, &bytes)),
        "input-missing"
    );
    assert!(host.starter().seen.borrow().is_empty());
}

#[test]
fn a_refusal_of_the_runner_shows_its_code() {
    let host = handler(Starts {
        refuse: Some("runs-too-deep"),
        ..Starts::default()
    });
    let bytes = wire(Mode::Act, "object.delete.direct", &[("subject", SUBJECT)]);
    assert_eq!(
        code_of(host.handle(&Call { owner: true }, &bytes)),
        "runs-too-deep"
    );
}

fn word_wire(module: &str, word: &str, params: &[(&str, &str)]) -> Vec<u8> {
    let params = params
        .iter()
        .map(|(n, v)| {
            (
                ParamName::parse(n).expect("a name"),
                fs_core_command::Param::Text((*v).to_owned()),
            )
        })
        .collect();
    let target = Target::Word {
        module: ModuleName::parse(module).expect("a module"),
        word: CommandWord::parse(word).expect("a word"),
    };
    encode(&Command::new(Mode::Act, target, params).expect("a command")).expect("bytes")
}

#[test]
fn a_word_starts_the_workflow_bound_to_it_through_the_same_path() {
    let host = handler(Starts::default());
    let bytes = word_wire("objects", "delete", &[("subject", SUBJECT)]);
    let got = answer_of(host.handle(&Call { owner: true }, &bytes));
    assert_eq!(got, CommandAnswer::Object(ObjectId::parse(RUN).expect("id")));
    assert_eq!(host.starter().seen.borrow().as_slice(), ["object.delete.direct"]);
}

#[test]
fn a_word_nothing_is_bound_to_is_refused_and_starts_nothing() {
    let host = handler(Starts::default());
    let bytes = word_wire("objects", "rename", &[]);
    assert_eq!(code_of(host.handle(&Call { owner: true }, &bytes)), "no-workflow-for-word");
    assert!(host.starter().seen.borrow().is_empty());
}

#[test]
fn a_word_is_gated_like_a_workflow() {
    let host = handler(Starts::default());
    let bytes = word_wire("objects", "delete", &[("subject", SUBJECT)]);
    assert_eq!(host.handle(&Call { owner: false }, &bytes), Answer::Refused("not-owner"));
}
