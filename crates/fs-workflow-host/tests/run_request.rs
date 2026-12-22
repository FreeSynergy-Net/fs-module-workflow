//! What a `workflow.run` command asks for is read once, at the edge, into a name and a typed subject.

mod common;

use common::*;
use fs_kernel_interfaces::module::Value;
use fs_kernel_interfaces::object::{Command, CommandKey, KindName};
use fs_workflow_host::RunRequest;

fn command(record: Option<&str>, args: &[(&str, &str)]) -> Command {
    let kind =
        <KindName as fs_kernel_interfaces::object::CheckedName>::parse("Workflow").expect("a kind");
    let mut command = Command::new(
        kind,
        "Create",
        &CommandKey::parse("workflow.run").expect("a key"),
    );
    if let Some(id) = record {
        command = command.on(id);
    }
    for (path, text) in args {
        command.what.args.push(Value::new(path, text));
    }
    command
}

#[test]
fn name_record_and_fields_become_a_typed_request() {
    let asked = command(
        Some("record-7"),
        &[("name", "object.create.direct"), ("field.title", "Hello")],
    );
    let request = RunRequest::read(&asked).expect("a request");
    assert_eq!(request.name().as_str(), "object.create.direct");
    assert_eq!(
        request.into_subject().record().map(RecordRef::as_str),
        Some("record-7")
    );
}

#[test]
fn a_bad_ask_is_refused_never_ignored() {
    let refused = |c: Command| RunRequest::read(&c).is_err();
    assert!(refused(command(None, &[])), "no name");
    assert!(
        refused(command(None, &[("name", "a-b"), ("name", "c-d")])),
        "name twice"
    );
    assert!(
        refused(command(None, &[("name", "Not A Name")])),
        "not a name"
    );
    assert!(
        refused(command(Some("has space"), &[("name", "a-b")])),
        "bad record"
    );
    assert!(
        refused(command(None, &[("name", "a-b"), ("field.", "x")])),
        "empty field name"
    );
    assert!(
        refused(command(
            None,
            &[("name", "a-b"), ("field.t", "1"), ("field.t", "2")]
        )),
        "field twice"
    );
    assert!(
        refused(command(None, &[("name", "a-b"), ("surprise", "1")])),
        "unknown argument"
    );
}

#[test]
fn a_request_runs_through_the_host_door_like_a_direct_start() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let door = FakeDoor::for_link(who(Actor::Person), host_declaration());
    let asked = command(
        Some("record-7"),
        &[("name", "object.create.direct"), ("field.title", "Hello")],
    );
    let (tasks, targets) = (TaskRegistry::standard(), targets());
    let runner = HostRunner::new(&shelf, &tasks, &targets, Budget::of([(STEPS, 10)]));
    let report =
        block_on(runner.start_request(&door, RunRequest::read(&asked).expect("a request")));
    assert!(
        matches!(report.outcome, RunOutcome::Finished),
        "{:?}",
        report.outcome
    );
    assert_eq!(door.applied.borrow()[0].what.command, "workflow.create");
}
