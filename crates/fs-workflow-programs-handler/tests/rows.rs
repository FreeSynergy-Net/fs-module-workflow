//! Rows of the install push handler: the seat decides first, the words read strictly, the table answers whole.

use std::cell::Cell;
use std::rc::Rc;

use fs_core_command::{
    Command, CommandAnswer, Mode, Param, ParamName, RefusalCode, Target, decode_answer, encode,
};
use fs_core_connector::{Answer, Handler};
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};
use fs_workflow_programs::{Bounds, Origin, Provenance};
use fs_workflow_programs_handler::{Clock, ProgramsHandler, Seat};

/// A verified call, as far as these rows need it: who is calling.
struct Caller {
    package_host: bool,
    origin: Origin,
}

struct Seats;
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

struct Ticks(Rc<Cell<u64>>);
impl Clock for Ticks {
    fn now(&self) -> u64 {
        self.0.get()
    }
}

const HOST: Caller = Caller {
    package_host: true,
    origin: Origin::Machine,
};
const KEY: &str = "01920000-0000-7000-8000-000000000001";

fn handler() -> ProgramsHandler<Seats, Ticks> {
    ProgramsHandler::new(Seats, Ticks(Rc::new(Cell::new(0))), Bounds::default())
}

fn call(word: &str, params: &[(&str, &str)]) -> Vec<u8> {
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

fn code(answer: &Answer) -> String {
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

fn install(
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
fn commit(h: &ProgramsHandler<Seats, Ticks>, package: &str, generation: &str) -> String {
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

#[test]
fn install_then_commit_makes_the_programs_active() {
    let h = handler();
    assert_eq!(install(&h, &HOST, "a", "1", "alpha,beta"), "accepted");
    assert!(h.with_table(|t| {
        t.active_owner(&fs_core_value::ProgramName::parse("alpha").unwrap())
            .is_none()
    }));
    assert_eq!(commit(&h, "a", "1"), "accepted");
    assert!(h.with_table(|t| {
        t.active_owner(&fs_core_value::ProgramName::parse("beta").unwrap())
            .is_some()
    }));
}

#[test]
fn another_seat_with_the_same_words_is_not_your_seat_and_nothing_changes() {
    let h = handler();
    let other = Caller {
        package_host: false,
        origin: Origin::Machine,
    };
    assert_eq!(install(&h, &other, "a", "1", "alpha"), "not-your-seat");
    assert_eq!(commit(&h, "a", "1"), "unknown-stage");
}

#[test]
fn a_call_that_does_not_read_is_bad_call() {
    let h = handler();
    for params in [
        vec![
            ("kind", "rpm"),
            ("package", "a"),
            ("generation", "x"),
            ("key", KEY),
            ("programs", "alpha"),
        ],
        vec![
            ("kind", "rpm"),
            ("package", "a"),
            ("generation", "1"),
            ("key", "short"),
            ("programs", "alpha"),
        ],
        vec![
            ("package", "a"),
            ("generation", "1"),
            ("key", KEY),
            ("programs", "alpha"),
        ],
        vec![
            ("kind", "RPM"),
            ("package", "a"),
            ("generation", "1"),
            ("key", KEY),
            ("programs", "alpha"),
        ],
        vec![
            ("kind", "rpm"),
            ("package", "a b"),
            ("generation", "1"),
            ("key", KEY),
            ("programs", "alpha"),
        ],
    ] {
        assert_eq!(
            code(&h.handle(&HOST, &call("install", &params))),
            "bad-call"
        );
    }
    assert_eq!(code(&h.handle(&HOST, &call("remove-all", &[]))), "bad-call");
    assert_eq!(code(&h.handle(&HOST, b"not a command")), "bad-call");
}

#[test]
fn the_refusals_of_the_table_come_back_by_name() {
    let h = handler();
    assert_eq!(install(&h, &HOST, "a", "5", "alpha"), "accepted");
    assert_eq!(commit(&h, "a", "5"), "accepted");
    assert_eq!(install(&h, &HOST, "a", "4", "alpha"), "stale");
    assert_eq!(install(&h, &HOST, "b", "1", "alpha"), "owned");
    assert_eq!(install(&h, &HOST, "b", "1", "Bad_Name"), "bound");
    assert_eq!(commit(&h, "b", "1"), "unknown-stage");
}

#[test]
fn uninstall_and_sync_work_through_the_words() {
    let h = handler();
    assert_eq!(install(&h, &HOST, "a", "1", "alpha"), "accepted");
    assert_eq!(commit(&h, "a", "1"), "accepted");
    let gone = call(
        "uninstall",
        &[("kind", "rpm"), ("package", "a"), ("generation", "2")],
    );
    assert_eq!(code(&h.handle(&HOST, &gone)), "accepted");
    let sync = call(
        "sync",
        &[
            ("table-generation", "3"),
            ("page", "1"),
            ("pages", "1"),
            ("packages", "rpm\tb\t1\tgamma,delta\ndeb\tb\t1\tepsilon"),
        ],
    );
    assert_eq!(code(&h.handle(&HOST, &sync)), "accepted");
    assert!(h.with_table(|t| {
        t.active_owner(&fs_core_value::ProgramName::parse("epsilon").unwrap())
            .is_some()
    }));
    let old = call(
        "sync",
        &[
            ("table-generation", "2"),
            ("page", "1"),
            ("pages", "1"),
            ("packages", ""),
        ],
    );
    assert_eq!(code(&h.handle(&HOST, &old)), "stale");
}

#[test]
fn a_stage_older_than_the_bound_is_gone_at_the_next_call() {
    let now = Rc::new(Cell::new(0));
    let h = ProgramsHandler::new(
        Seats,
        Ticks(now.clone()),
        Bounds {
            stage_seconds: 10,
            ..Bounds::default()
        },
    );
    assert_eq!(install(&h, &HOST, "a", "1", "alpha"), "accepted");
    now.set(11);
    assert_eq!(commit(&h, "a", "1"), "unknown-stage");
}

#[test]
fn the_provenance_of_a_job_behind_the_call_is_kept() {
    let h = handler();
    let job = Caller {
        package_host: true,
        origin: Origin::Ai,
    };
    assert_eq!(install(&h, &job, "a", "1", "alpha"), "accepted");
    assert_eq!(commit(&h, "a", "1"), "accepted");
    let kept = h.with_table(|t| {
        t.provenance(&fs_workflow_programs::Owner {
            kind: "rpm".into(),
            package: "a".into(),
        })
        .cloned()
    });
    assert_eq!(
        kept,
        Some(Provenance {
            origin: Origin::Ai,
            seat: Some("packages".to_owned()),
            principal: "person:owner".to_owned()
        })
    );
}

#[test]
fn a_paged_sync_applies_at_the_last_page() {
    let h = handler();
    let first = call(
        "sync",
        &[
            ("table-generation", "1"),
            ("page", "1"),
            ("pages", "2"),
            ("packages", "rpm\ta\t1\talpha"),
        ],
    );
    assert_eq!(code(&h.handle(&HOST, &first)), "accepted");
    assert!(h.with_table(|t| {
        t.active_owner(&fs_core_value::ProgramName::parse("alpha").unwrap())
            .is_none()
    }));
    let last = call(
        "sync",
        &[
            ("table-generation", "1"),
            ("page", "2"),
            ("pages", "2"),
            ("packages", "rpm\tb\t1\tbeta"),
        ],
    );
    assert_eq!(code(&h.handle(&HOST, &last)), "accepted");
    assert!(h.with_table(|t| {
        t.active_owner(&fs_core_value::ProgramName::parse("alpha").unwrap())
            .is_some()
    }));
}

fn at(word: &str, table: &str, rest: &[(&str, &str)]) -> Vec<u8> {
    let mut params = vec![("table-generation", table)];
    params.extend_from_slice(rest);
    call(word, &params)
}

#[test]
fn a_late_old_sync_is_refused_and_the_newer_install_stays_active() {
    let h = handler();
    let rest = [
        ("kind", "rpm"),
        ("package", "p"),
        ("generation", "1"),
        ("key", KEY),
    ];
    let mut install_params = rest.to_vec();
    install_params.push(("programs", "alpha"));
    assert_eq!(
        code(&h.handle(&HOST, &at("install", "11", &install_params))),
        "accepted"
    );
    assert_eq!(
        code(&h.handle(&HOST, &at("commit", "11", &rest))),
        "accepted"
    );
    let late = at(
        "sync",
        "10",
        &[("page", "1"), ("pages", "1"), ("packages", "")],
    );
    assert_eq!(code(&h.handle(&HOST, &late)), "stale");
    assert!(h.with_table(|t| {
        t.active_owner(&fs_core_value::ProgramName::parse("alpha").unwrap())
            .is_some()
    }));
}

#[test]
fn a_refused_call_does_not_raise_the_table_generation_seen() {
    let h = handler();
    let rest = [
        ("kind", "rpm"),
        ("package", "p"),
        ("generation", "1"),
        ("key", KEY),
        ("programs", "Bad_Name"),
    ];
    assert_eq!(code(&h.handle(&HOST, &at("install", "50", &rest))), "bound");
    let sync = at(
        "sync",
        "3",
        &[("page", "1"), ("pages", "1"), ("packages", "")],
    );
    assert_eq!(code(&h.handle(&HOST, &sync)), "accepted");
}

#[test]
fn a_call_without_a_table_generation_does_not_read() {
    let h = handler();
    let body = encode(
        &Command::new(
            Mode::Act,
            Target::Word {
                module: ModuleName::parse("workflow").unwrap(),
                word: CommandWord::parse("uninstall").unwrap(),
            },
            vec![
                (
                    ParamName::parse("kind").unwrap(),
                    Param::Text("rpm".to_owned()),
                ),
                (
                    ParamName::parse("package").unwrap(),
                    Param::Text("p".to_owned()),
                ),
                (
                    ParamName::parse("generation").unwrap(),
                    Param::Text("1".to_owned()),
                ),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(code(&h.handle(&HOST, &body)), "bad-call");
}
