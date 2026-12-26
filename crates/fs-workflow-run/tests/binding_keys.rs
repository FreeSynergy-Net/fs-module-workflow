//! WV-3 head B: the document keys that bind a workflow to a word are read exactly. A key that only LOOKS like one is refused with its name
//! (never ignored, never normalized); a binding key whose value is not a text is refused; an absent key and an empty one never share bytes.

use fs_workflow::Plan;
use fs_workflow_import_swf::Walker;
use fs_workflow_run::{UnknownTask, WorkflowDigest, read_plan};

fn plan_with(metadata: &str) -> Result<Plan, UnknownTask> {
    let text = format!(
        "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: keys\n  version: 0.0.1\n  title: kit\n  metadata:\n{metadata}\ndo:\n  - one:\n      call: act:1.0.0@rec\n"
    );
    let workflow = Walker
        .walk(&text, "keys.yaml")
        .expect("a workflow")
        .workflow;
    read_plan(&workflow)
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
        "    freesynergy.net:kind: Entry\n    freesynergy.net:word: delete\n    freesynergy.net:profile: narrow.one\n    freesynergy.net:group: some-group",
    )
    .expect("read");
    assert_eq!(plan.binding.kind.as_deref(), Some("Entry"));
    // the other known words (`profile`, `group`) are not binding keys and read fine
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

/// WV-3 head B slice 4 (A1 K1): the namespace `freesynergy.net:` is CLOSED. A key under it that is not one of the six known words is
/// refused, whether it is a typo or a look-alike with a non-ASCII letter (a Cyrillic "і" in `kind`), so a binding key can never be lost
/// silently.
#[test]
fn the_namespace_is_closed_and_a_non_ascii_look_alike_is_refused() {
    assert_eq!(
        refused_key("    freesynergy.net:note: anything"),
        "freesynergy.net:note"
    );
    let cyrillic = "freesynergy.net:k\u{456}nd";
    assert_eq!(refused_key(&format!("    {cyrillic}: Entry")), cyrillic);
    // a flow without any of these is fine
    assert!(plan_with("    freesynergy.net:word: delete").is_ok());
}

/// WV-3 head B slice 4 (A4, A3): an UNTYPED value (a list or a map) under a binding key is no longer read as absent: the importer keeps
/// the name and the check refuses it.
#[test]
fn an_untyped_value_under_a_binding_key_is_refused_with_the_key() {
    assert_eq!(
        refused_key("    freesynergy.net:variant: [confirmed]\n    freesynergy.net:word: delete"),
        "freesynergy.net:variant"
    );
    assert_eq!(
        refused_key("    freesynergy.net:for: {a: b}"),
        "freesynergy.net:for"
    );
    // an untyped value under a key outside the six words of the namespace is refused as well (closed namespace)
    assert_eq!(
        refused_key("    freesynergy.net:other: {a: b}"),
        "freesynergy.net:other"
    );
    // an untyped value under a known non-binding word is not our business here (the door's profile reader refuses it itself)
    assert!(plan_with("    freesynergy.net:profile: {a: b}").is_ok());
}

/// More untyped entries than the names fit: the check cannot know what they hide, so it refuses.
#[test]
fn too_many_untyped_entries_refuse_because_their_names_are_gone() {
    let metadata = (0..=fs_workflow::UNTYPED_NAMES_MAX)
        .map(|index| format!("    'x.org:a{index}': [1]"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(refused_key(&metadata), "<names not kept>");
}
