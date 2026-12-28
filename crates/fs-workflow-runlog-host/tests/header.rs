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
    let columns = header_columns(&header(None));
    assert_eq!(column(&columns, "workflow"), Some("new-task"));
    assert_eq!(column(&columns, "state"), Some("running"));
    // `PlanDigest::of` keeps the bytes it is given: the single byte `d` is `64` in hex.
    assert_eq!(column(&columns, "digest"), Some("64"));
    assert_eq!(columns.len(), 3);
}

#[test]
fn a_start_through_a_word_writes_the_module_the_word_and_the_setting() {
    let via = ViaWord {
        module: ModuleName::parse("objects").expect("a module"),
        word: CommandWord::parse("delete").expect("a word"),
        setting: Some("strict".to_owned()),
    };
    let columns = header_columns(&header(Some(via)));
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
    let columns = header_columns(&header(Some(via)));
    assert_eq!(column(&columns, "setting"), None);
}
