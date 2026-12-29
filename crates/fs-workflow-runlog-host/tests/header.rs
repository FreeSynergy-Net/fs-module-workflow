//! The columns of a run's header row: the workflow, the state, the digest and the word and setting that chose the workflow.

use fs_core_command::WorkflowName;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName, Reference};
use fs_workflow_act::ViaWord;
use fs_workflow_runlog_host::header_columns;
use fs_workflow_runner::{PlanDigest, RunHeader};

fn header(via: Option<ViaWord>) -> RunHeader {
    RunHeader {
        workflow: WorkflowName::parse("new-task").expect("a name"),
        digest: PlanDigest::of(b"d"),
        initiator: Reference::parse("person:a").expect("a reference"),
        via,
    }
}

fn column<'a>(columns: &'a [(String, String)], name: &str) -> Option<&'a str> {
    columns
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

#[test]
fn a_start_by_name_writes_the_workflow_the_state_and_the_digest_only() {
    let columns = header_columns(&header(None), 0).expect("a start inside the years 0 to 9999");
    assert_eq!(column(&columns, "workflow"), Some("new-task"));
    assert_eq!(column(&columns, "state"), Some("running"));
    // `PlanDigest::of` keeps the bytes it is given: the single byte `d` is `64` in hex.
    assert_eq!(column(&columns, "digest"), Some("64"));
    assert_eq!(columns.len(), 4);
}

#[test]
fn a_start_through_a_word_writes_the_module_the_word_and_the_setting() {
    let via = ViaWord {
        module: ModuleName::parse("objects").expect("a module"),
        word: CommandWord::parse("delete").expect("a word"),
        setting: Some("strict".to_owned()),
    };
    let columns =
        header_columns(&header(Some(via)), 0).expect("a start inside the years 0 to 9999");
    assert_eq!(column(&columns, "module"), Some("objects"));
    assert_eq!(column(&columns, "word"), Some("delete"));
    assert_eq!(column(&columns, "setting"), Some("strict"));
}

#[test]
fn the_declared_default_writes_no_setting() {
    let via = ViaWord {
        module: ModuleName::parse("objects").expect("a module"),
        word: CommandWord::parse("delete").expect("a word"),
        setting: None,
    };
    let columns =
        header_columns(&header(Some(via)), 0).expect("a start inside the years 0 to 9999");
    assert_eq!(column(&columns, "setting"), None);
}

#[test]
fn the_name_is_the_workflow_key_and_the_start_in_utc() {
    // 2026-12-29T03:12:02Z is 1_798_513_922 s since 1970; the milliseconds below the second are dropped.
    let columns = header_columns(&header(None), 1_798_513_922_999)
        .expect("a start inside the years 0 to 9999");
    assert_eq!(
        column(&columns, "name"),
        Some("new-task@2026-12-29T03:12:02.999Z")
    );
}

#[test]
fn the_name_follows_the_start_moment_only() {
    let first = header_columns(&header(None), 0).expect("a start inside the years 0 to 9999");
    let second =
        header_columns(&header(None), 86_400_000).expect("a start inside the years 0 to 9999");
    assert_eq!(
        column(&first, "name"),
        Some("new-task@1970-01-01T00:00:00.000Z")
    );
    assert_eq!(
        column(&second, "name"),
        Some("new-task@1970-01-02T00:00:00.000Z")
    );
}

#[test]
fn a_start_outside_the_years_zero_to_nine_thousand_nine_hundred_ninety_nine_is_refused() {
    assert!(header_columns(&header(None), i64::MAX).is_none());
    assert!(header_columns(&header(None), i64::MIN).is_none());
}

#[test]
fn the_name_holds_the_leap_day_and_a_moment_before_the_epoch() {
    let leap = header_columns(&header(None), 951_782_400_000).expect("year 2000");
    assert_eq!(
        column(&leap, "name"),
        Some("new-task@2000-02-29T00:00:00.000Z")
    );
    let before = header_columns(&header(None), -1000).expect("year 1969");
    assert_eq!(
        column(&before, "name"),
        Some("new-task@1969-12-31T23:59:59.000Z")
    );
}
