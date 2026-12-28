//! The digest of the rows holds the whole binding (program, kind, word, variant): an approval bound to a digest never fits another binding.

use fs_core_command::WorkflowName;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName, ProgramName};
use fs_workflow_runner::{FlowRow, PlanDigest, PlanRows, StepRow, plan_from_rows};

fn rows() -> PlanRows {
    PlanRows {
        name: WorkflowName::parse("object.create").unwrap(),
        program: None,
        kind: None,
        word: None,
        variant: None,
        steps: vec![StepRow {
            id: "make".to_owned(),
            task: "call".to_owned(),
            module: Some(ModuleName::parse("notes").unwrap()),
            word: Some(CommandWord::parse("create").unwrap()),
            flow: FlowRow::End,
            operator: None,
            seat: None,
        }],
        arguments: Vec::new(),
        cases: Vec::new(),
        tests: Vec::new(),
        members: 0,
        unread: Vec::new(),
    }
}

fn digest(rows: &PlanRows) -> PlanDigest {
    plan_from_rows(rows).unwrap().digest().clone()
}

fn bound(set: impl FnOnce(&mut PlanRows)) -> PlanRows {
    let mut changed = rows();
    set(&mut changed);
    changed
}

#[test]
fn the_same_binding_gives_the_same_digest() {
    let one = bound(|r| {
        r.kind = Some("start".to_owned());
        r.word = Some("create".to_owned());
        r.variant = Some("quick".to_owned());
    });
    let two = one.clone();
    assert_eq!(digest(&one), digest(&two));
}

#[test]
fn a_changed_kind_changes_the_digest() {
    let one = bound(|r| r.kind = Some("start".to_owned()));
    let two = bound(|r| r.kind = Some("check".to_owned()));
    assert_ne!(digest(&one), digest(&two));
    assert_ne!(digest(&one), digest(&rows()));
}

#[test]
fn a_changed_word_changes_the_digest() {
    let one = bound(|r| r.word = Some("create".to_owned()));
    let two = bound(|r| r.word = Some("delete".to_owned()));
    assert_ne!(digest(&one), digest(&two));
    assert_ne!(digest(&one), digest(&rows()));
}

#[test]
fn a_changed_variant_changes_the_digest() {
    let one = bound(|r| r.variant = Some("quick".to_owned()));
    let two = bound(|r| r.variant = Some("full".to_owned()));
    assert_ne!(digest(&one), digest(&two));
    assert_ne!(digest(&one), digest(&rows()));
}

#[test]
fn a_changed_program_still_changes_the_digest() {
    let one = bound(|r| r.program = Some(ProgramName::parse("tasks").unwrap()));
    let two = bound(|r| r.program = Some(ProgramName::parse("notes").unwrap()));
    assert_ne!(digest(&one), digest(&two));
}

#[test]
fn absent_and_empty_never_give_the_same_digest() {
    let absent = rows();
    for set in [
        (|r: &mut PlanRows| r.kind = Some(String::new())) as fn(&mut PlanRows),
        |r| r.word = Some(String::new()),
        |r| r.variant = Some(String::new()),
    ] {
        assert_ne!(digest(&absent), digest(&bound(set)));
    }
}

#[test]
fn the_text_cannot_move_between_the_keys() {
    let in_kind = bound(|r| r.kind = Some("create".to_owned()));
    let in_word = bound(|r| r.word = Some("create".to_owned()));
    let in_variant = bound(|r| r.variant = Some("create".to_owned()));
    assert_ne!(digest(&in_kind), digest(&in_word));
    assert_ne!(digest(&in_word), digest(&in_variant));
    assert_ne!(digest(&in_kind), digest(&in_variant));
}
