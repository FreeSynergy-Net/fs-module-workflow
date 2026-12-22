//! The run entry through a door that judges like the host (against fakes).

mod common;

use common::*;

#[test]
fn running_create_direct_through_the_host_door_creates_the_record() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let door = FakeDoor::for_link(who(Actor::Person), host_declaration());
    let subject = Subject::of(RecordRef::parse("record-7").unwrap()).with_field("title", "Hello");
    let report = start(&shelf, &door, FOUR[0], subject);
    assert!(
        matches!(report.outcome, RunOutcome::Finished),
        "{:?}",
        report.outcome
    );
    let sent = door.applied.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].what.command, "workflow.create");
    assert_eq!(sent[0].what.record.as_deref(), Some("record-7"));
    assert!(
        sent[0]
            .what
            .args
            .iter()
            .any(|v| v.path == "title" && v.text == "Hello")
    );
    assert_eq!(report.applied.len(), 1);
}

#[test]
fn a_run_on_an_ai_or_bot_seat_is_refused_by_the_default_audience() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let door = FakeDoor::for_link(who(Actor::Bot), host_declaration());
    let report = start(&shelf, &door, FOUR[0], Subject::none());
    assert!(
        matches!(report.outcome, RunOutcome::Refused { .. }),
        "{:?}",
        report.outcome
    );
    assert!(door.applied.borrow().is_empty());
}

#[test]
fn a_delete_runs_only_after_the_operator_says_yes() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let door = FakeDoor::for_link(who(Actor::Person), host_declaration());
    let report = start(
        &shelf,
        &door,
        FOUR[1],
        Subject::of(RecordRef::parse("r1").unwrap()),
    );
    assert!(
        matches!(report.outcome, RunOutcome::Finished),
        "{:?}",
        report.outcome
    );
    assert_eq!(door.applied.borrow()[0].what.command, "workflow.delete");
}

#[test]
fn a_missing_record_is_a_refused_run() {
    let shelf = FakeShelf::default();
    let door = FakeDoor::for_link(who(Actor::Person), host_declaration());
    let report = start(&shelf, &door, "nothing-here", Subject::none());
    assert!(matches!(report.outcome, RunOutcome::Refused { .. }));
    assert!(door.applied.borrow().is_empty());
}

#[test]
fn a_bad_record_reference_is_refused_at_the_edge() {
    for bad in ["", "a b", "x\n", &"y".repeat(300)] {
        assert!(RecordRef::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_step_own_value_wins_over_the_subject() {
    use fs_kernel_interfaces::module::Value;
    let subject = Subject::of(RecordRef::parse("r1").unwrap())
        .with_field("a", "from-subject")
        .with_field("b", "b");
    let merged = subject.merged_with(&[Value::new("a", "from-step")]);
    let a: Vec<_> = merged.iter().filter(|v| v.path == "a").collect();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].text, "from-step");
    assert_eq!(merged[0].path, "id");
}
