//! WV-3 head B: the document keys that bind a workflow to a word are read exactly. A key that only LOOKS like one is refused with its name
//! (never ignored, never normalized); a binding key whose value is not a text is refused; an absent key and an empty one never share bytes.

use fs_workflow_import_swf::Walker;
use fs_workflow_run::{Plan, UnknownTask, WorkflowDigest};

fn plan_with(metadata: &str) -> Result<Plan, UnknownTask> {
    let text = format!(
        "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: keys\n  version: 0.0.1\n  title: kit\n  metadata:\n{metadata}\ndo:\n  - one:\n      call: act:1.0.0@rec\n"
    );
    let workflow = Walker
        .walk(&text, "keys.yaml")
        .expect("a workflow")
        .workflow;
    Plan::read(&workflow)
}

fn refused_key(metadata: &str) -> String {
    match plan_with(metadata).expect_err("refused") {
        UnknownTask::BadBinding { key } => key,
        other => panic!("another refusal: {other:?}"),
    }
}

#[test]
fn a_look_alike_of_a_binding_key_is_refused_with_its_name() {
    for key in [
        "freesynergy.net:Kind",
        "freesynergy.net:WORD",
        "other.net:kind",
        "kind",
    ] {
        let metadata = format!("    '{key}': Entry\n    freesynergy.net:word: delete");
        assert_eq!(refused_key(&metadata), key, "{key}");
    }
}

#[test]
fn a_binding_key_that_holds_no_text_is_refused() {
    for line in [
        "    freesynergy.net:kind: 7",
        "    freesynergy.net:word: true",
        "    freesynergy.net:variant: 3",
    ] {
        let key = line.trim().split(':').take(2).collect::<Vec<_>>().join(":");
        assert_eq!(refused_key(line), key, "{line}");
    }
}

#[test]
fn the_exact_keys_and_other_keys_are_read() {
    let plan = plan_with(
        "    freesynergy.net:kind: Entry\n    freesynergy.net:word: delete\n    freesynergy.net:profile: narrow.one\n    freesynergy.net:note: anything",
    )
    .expect("read");
    assert_eq!(plan.binding.kind.as_deref(), Some("Entry"));
    // a key with another bare name is none of our business: `profile` and `note` are not binding keys
    assert!(plan_with("    freesynergy.net:profile: narrow.one").is_ok());
}

#[test]
fn an_absent_key_and_an_empty_key_never_give_the_same_digest() {
    let absent = plan_with("    freesynergy.net:word: delete").expect("read");
    let empty = plan_with("    freesynergy.net:word: delete\n    freesynergy.net:variant: ''")
        .expect("read");
    assert_eq!(empty.binding.variant.as_deref(), Some(""));
    assert_eq!(absent.binding.variant, None);
    assert_ne!(
        WorkflowDigest::of(&absent).expect("a digest"),
        WorkflowDigest::of(&empty).expect("a digest"),
        "tag 0 against tag 1 with a length of 0"
    );
}

/// A key with a space in it cannot be a metadata key at all: the importer keeps it out of the typed entries and counts it, so it can never
/// bind (the door then lacks `kind` or `word` and refuses). It is named here so nobody expects the look-alike refusal to see it.
#[test]
fn a_key_with_a_space_is_untyped_and_never_binds() {
    let text = "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: keys\n  version: 0.0.1\n  title: kit\n  metadata:\n    'freesynergy.net:kind ': Entry\n    freesynergy.net:word: delete\ndo:\n  - one:\n      call: act:1.0.0@rec\n";
    let workflow = Walker.walk(text, "keys.yaml").expect("a workflow").workflow;
    assert_eq!(workflow.metadata.untyped(), 1);
    assert!(fs_workflow_run::ActionBinding::read(&workflow).is_none());
}
