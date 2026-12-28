//! Rows of the install push handler: the sync words, paged and whole.

use fs_core_command::{Command, Mode, Param, ParamName, Target, encode};
use fs_core_connector::Handler;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};

mod common;
use common::*;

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
