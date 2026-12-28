//! Shared helpers of the Act handler tests.

#![allow(dead_code, unused_imports)]

use std::cell::RefCell;

use fs_core_command::{
    Command, CommandAnswer, Mode, ParamName, RefusalCode, Target, WorkflowName, decode_answer,
    encode,
};
use fs_core_connector::{Answer, Handler};
use fs_core_value::{BasicValue as _, CheckedName as _, CommandWord, ModuleName, ObjectId};
use fs_workflow_act::{ActStart, DeclaredInput};
use fs_workflow_act_handler::{ActHandler, Gate, Resolved, StartRefused, Starter, Workflows};

pub const RUN: &str = "0193a5c0-7d3e-7000-8000-0000000000aa";

pub struct Call {
    pub owner: bool,
    /// The person's setting for the variant of `objects.delete`.
    pub variant: Option<&'static str>,
}

pub struct OwnerOnly;

impl Gate<Call> for OwnerOnly {
    fn admits(&self, call: &Call) -> Result<(), &'static str> {
        if call.owner { Ok(()) } else { Err("not-owner") }
    }
}

pub struct Known;

impl Workflows<Call> for Known {
    fn declared_inputs(&self, name: &WorkflowName) -> Option<Vec<DeclaredInput>> {
        matches!(
            name.as_str(),
            "object.delete.direct" | "object.delete.confirmed"
        )
        .then(|| {
            vec![DeclaredInput::required(
                ParamName::parse("subject").expect("a name"),
            )]
        })
    }

    fn workflow_for_word(
        &self,
        by: &Call,
        module: &ModuleName,
        word: &CommandWord,
    ) -> Option<Resolved> {
        (module.as_str() == "objects" && word.as_str() == "delete").then(|| {
            // The caller's setting picks one of the two bound variants; the declared default runs without a setting.
            let (name, setting) = match by.variant {
                Some("confirmed") => ("object.delete.confirmed", Some("confirmed".to_owned())),
                _ => ("object.delete.direct", None),
            };
            Resolved {
                workflow: WorkflowName::parse(name).expect("a workflow"),
                setting,
            }
        })
    }
}

#[derive(Default)]
pub struct Starts {
    pub seen: RefCell<Vec<String>>,
    pub via: RefCell<Vec<Option<fs_workflow_act::ViaWord>>>,
    pub refuse: Option<&'static str>,
}

impl Starter<Call> for Starts {
    fn start(&self, _by: &Call, what: &ActStart) -> Result<ObjectId, StartRefused> {
        self.seen.borrow_mut().push(what.workflow.to_string());
        self.via.borrow_mut().push(what.via.clone());
        match self.refuse {
            Some(code) => Err(StartRefused(code)),
            None => Ok(ObjectId::parse(RUN).expect("an id")),
        }
    }
}

pub fn wire(mode: Mode, name: &str, params: &[(&str, &str)]) -> Vec<u8> {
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

pub fn answer_of(answer: Answer) -> CommandAnswer {
    match answer {
        Answer::Body(bytes) => decode_answer(&bytes).expect("an answer"),
        Answer::Refused(code) => panic!("refused at the door: {code}"),
    }
}

pub fn code_of(answer: Answer) -> String {
    match answer_of(answer) {
        CommandAnswer::Refused(refusal) => refusal.code.as_text(),
        other => panic!("not a refusal: {other:?}"),
    }
}

pub fn handler(starts: Starts) -> ActHandler<OwnerOnly, Known, Starts> {
    ActHandler::new(OwnerOnly, Known, starts)
}

pub const SUBJECT: &str = "0193a5c0-7d3e-7000-8000-000000000001";

pub fn word_wire(module: &str, word: &str, params: &[(&str, &str)]) -> Vec<u8> {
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
