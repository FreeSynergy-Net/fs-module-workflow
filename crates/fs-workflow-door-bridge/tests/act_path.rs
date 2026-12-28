//! The whole Act path over real parts: a stamp minted by the door, a connection of the connector, the door client's check, the owner gate,
//! the handler and the runner; only the module a step calls, the plans and the run log are fakes.

#![cfg(unix)]

#![cfg(all(unix, fs_core_os_fake))]

mod support;

use fs_core_command::CommandAnswer;
use fs_core_value::{BasicValue as _, ObjectId};
use fs_workflow_runner::RunState;
use support::*;

#[test]
fn the_owner_starts_a_workflow_and_the_run_is_an_object_the_module_was_called_for_the_owner() {
    let (answer, seen) = call(
        "person:a",
        &act("object.create.direct", &[("title", "Buy milk")]),
    );
    assert_eq!(answer, CommandAnswer::Object(ObjectId::parse(RUN).unwrap()));
    // the module verified the stamp itself: the caller is the RUN (its reference), it acts as a run, the principal is the owner
    assert_eq!(
        *seen.callers.lock().unwrap(),
        [(
            format!("urn:uuid:{RUN}"),
            "person:a".to_owned(),
            fs_core_contract::Acting::Run
        )]
    );
    assert_eq!(
        *seen.sent.lock().unwrap(),
        [(
            "create".to_owned(),
            vec![("title".to_owned(), "Buy milk".to_owned())]
        )]
    );
    assert_eq!(
        seen.headers.lock().unwrap()[0].initiator.canonical(),
        "person:a"
    );
    assert_eq!(*seen.steps.lock().unwrap(), [(1, RunState::Done)]);
}

#[test]
fn another_person_gets_the_one_refusal_and_nothing_starts() {
    let (answer, seen) = call("person:b", &act("object.create.direct", &[("title", "x")]));
    assert_eq!(refusal_code(&answer), "act-refused");
    assert!(seen.headers.lock().unwrap().is_empty());
    assert!(seen.sent.lock().unwrap().is_empty());
}

#[test]
fn an_input_the_workflow_does_not_declare_is_refused_before_any_run() {
    let (answer, seen) = call(
        "person:a",
        &act("object.create.direct", &[("title", "x"), ("color", "red")]),
    );
    assert_eq!(refusal_code(&answer), "input-undeclared");
    assert!(seen.headers.lock().unwrap().is_empty());
}

#[test]
fn a_workflow_nobody_knows_is_refused_as_missing() {
    let (answer, seen) = call("person:a", &act("object.no.such", &[]));
    assert_eq!(refusal_code(&answer), "workflow-missing");
    assert!(seen.sent.lock().unwrap().is_empty());
}

#[test]
fn a_non_owner_asking_for_an_unknown_workflow_gets_the_same_one_refusal() {
    let (known, _) = call("person:b", &act("object.create.direct", &[("title", "x")]));
    let (unknown, seen) = call("person:b", &act("object.no.such", &[]));
    assert_eq!(refusal_code(&known), "act-refused");
    assert_eq!(known, unknown);
    assert!(seen.sent.lock().unwrap().is_empty());
}
