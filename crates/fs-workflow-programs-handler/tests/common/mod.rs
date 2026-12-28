//! Shared helpers of these rows.

#![allow(dead_code)]

use fs_core_command::{
    Command, CommandAnswer, Mode, Param, ParamName, RefusalCode, Target, decode_answer, encode,
};
use fs_core_connector::{Answer, Handler};
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};
use fs_workflow_programs::{Bounds, Origin, Provenance};
use fs_workflow_programs_handler::{Clock, ProgramsHandler, Seat};
use std::cell::Cell;
use std::rc::Rc;

/// A verified call, as far as these rows need it: who is calling.
pub struct Caller {
    pub package_host: bool,
    pub origin: Origin,
}

pub struct Seats;
impl Seat<Caller> for Seats {
    fn is_package_host(&self, call: &Caller) -> bool {
        call.package_host
    }
    fn provenance(&self, call: &Caller) -> Provenance {
        Provenance {
            origin: call.origin,
            seat: Some("packages".to_owned()),
            principal: "person:owner".to_owned(),
        }
    }
}

pub struct Ticks(pub Rc<Cell<u64>>);
impl Clock for Ticks {
    fn now(&self) -> u64 {
        self.0.get()
    }
}

pub const HOST: Caller = Caller {
    package_host: true,
    origin: Origin::Machine,
};
pub const KEY: &str = "01920000-0000-7000-8000-000000000001";

pub fn handler() -> ProgramsHandler<Seats, Ticks> {
    ProgramsHandler::new(Seats, Ticks(Rc::new(Cell::new(0))), Bounds::default())
}

pub fn call(word: &str, params: &[(&str, &str)]) -> Vec<u8> {
    let target = Target::Word {
        module: ModuleName::parse("workflow").unwrap(),
        word: CommandWord::parse(word).unwrap(),
    };
    let mut params: Vec<(ParamName, Param)> = params
        .iter()
        .map(|(name, value)| {
            (
                ParamName::parse(name).unwrap(),
                Param::Text((*value).to_owned()),
            )
        })
        .collect();
    if !params
        .iter()
        .any(|(name, _)| name.as_str() == "table-generation")
    {
        params.push((
            ParamName::parse("table-generation").unwrap(),
            Param::Text("1".to_owned()),
        ));
    }
    encode(&Command::new(Mode::Act, target, params).unwrap()).unwrap()
}

pub fn code(answer: &Answer) -> String {
    match answer {
        Answer::Body(bytes) => match decode_answer(bytes).unwrap() {
            CommandAnswer::Output(value) => value.text().to_owned(),
            CommandAnswer::Refused(refusal) => match refusal.code {
                RefusalCode::Door(word) => word.to_string(),
                other => other.as_text(),
            },
            other => panic!("unexpected answer {other:?}"),
        },
        Answer::Refused(code) => (*code).to_owned(),
    }
}

pub fn install(
    h: &ProgramsHandler<Seats, Ticks>,
    who: &Caller,
    package: &str,
    generation: &str,
    programs: &str,
) -> String {
    let body = call(
        "install",
        &[
            ("kind", "rpm"),
            ("package", package),
            ("generation", generation),
            ("key", KEY),
            ("programs", programs),
        ],
    );
    code(&h.handle(who, &body))
}
pub fn commit(h: &ProgramsHandler<Seats, Ticks>, package: &str, generation: &str) -> String {
    code(&h.handle(
        &HOST,
        &call(
            "commit",
            &[
                ("kind", "rpm"),
                ("package", package),
                ("generation", generation),
                ("key", KEY),
            ],
        ),
    ))
}

pub fn at(word: &str, table: &str, rest: &[(&str, &str)]) -> Vec<u8> {
    let mut params = vec![("table-generation", table)];
    params.extend_from_slice(rest);
    call(word, &params)
}
