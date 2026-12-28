//! The Act handler: the gate first, then the command, then the start; the answer is `Object(run id)` or one stable refusal.

use fs_core_command::{CommandAnswer, Mode};
use fs_core_connector::{Answer, Handler};
use fs_core_value::{BasicValue as _, ObjectId};

mod common;
use common::*;

#[test]
fn the_owner_starts_a_run_and_gets_its_id() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Act, "object.delete.direct", &[("subject", SUBJECT)]);
    let got = answer_of(host.handle(
        &Call {
            owner: true,
            variant: None,
        },
        &bytes,
    ));
    assert_eq!(
        got,
        CommandAnswer::Object(ObjectId::parse(RUN).expect("id"))
    );
}

#[test]
fn a_caller_who_is_not_the_owner_is_stopped_before_the_bytes_are_read() {
    let host = handler(Starts::default());
    let answer = host.handle(
        &Call {
            owner: false,
            variant: None,
        },
        b"garbage",
    );
    assert_eq!(answer, Answer::Refused("not-owner"));
}

#[test]
fn nothing_starts_when_the_gate_refuses() {
    let starts = Starts::default();
    let host = handler(starts);
    let bytes = wire(Mode::Act, "object.delete.direct", &[("subject", SUBJECT)]);
    let _ = host.handle(
        &Call {
            owner: false,
            variant: None,
        },
        &bytes,
    );
    assert!(host.starter().seen.borrow().is_empty());
}

#[test]
fn bytes_that_are_no_command_refuse_with_the_format_syntax_code() {
    let host = handler(Starts::default());
    let code = code_of(host.handle(
        &Call {
            owner: true,
            variant: None,
        },
        b"nonsense",
    ));
    assert_eq!(code, "fs-command-syntax");
}

#[test]
fn an_unknown_workflow_is_refused_and_starts_nothing() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Act, "object.no.such", &[]);
    assert_eq!(
        code_of(host.handle(
            &Call {
                owner: true,
                variant: None
            },
            &bytes
        )),
        "workflow-missing"
    );
    assert!(host.starter().seen.borrow().is_empty());
}

#[test]
fn a_missing_required_input_is_refused_before_a_run_exists() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Act, "object.delete.direct", &[]);
    assert_eq!(
        code_of(host.handle(
            &Call {
                owner: true,
                variant: None
            },
            &bytes
        )),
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
        code_of(host.handle(
            &Call {
                owner: true,
                variant: None
            },
            &bytes
        )),
        "runs-too-deep"
    );
}
