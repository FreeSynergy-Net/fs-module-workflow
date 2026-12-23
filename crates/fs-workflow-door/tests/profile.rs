//! The profile of a workflow, read from the TYPED metadata the importer made once (and kept by the layer resolve): fail closed.
//!
//! Pattern: Specification asked over imported workflows; the door's own rows (the kit) are in `door.rs`.

use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::CheckedName as _;
use fs_workflow::Workflow;
use fs_workflow_import_swf::Walker;

fn imported(metadata: &str) -> Workflow {
    let text = format!(
        "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: kit.profiled\n  version: 0.0.1\n  title: kit\n  metadata:\n{metadata}\ndo:\n  - step:\n      call: update:0.0.1@fs\n"
    );
    Walker
        .walk(&text, "kit.profiled")
        .expect("a workflow")
        .workflow
}

/// The profile is read from the typed metadata the importer made once.
#[test]
fn a_named_profile_is_read_from_the_typed_metadata() {
    let workflow = imported("    freesynergy.net:profile: narrow.one");
    assert_eq!(
        fs_workflow_door::profile_of(&workflow).expect("a profile"),
        ProfileRef::named("narrow.one").expect("a name")
    );
}

/// Fail closed: an entry under the profile key that is not a text refuses; it is never the default.
#[test]
fn a_profile_that_is_not_a_text_refuses_and_never_defaults() {
    for entry in [
        "    freesynergy.net:profile: 7",
        "    freesynergy.net:profile: true",
        "    freesynergy.net:profile: [a, b]",
    ] {
        let refused = fs_workflow_door::profile_of(&imported(entry)).expect_err(entry);
        assert_eq!(refused.detail(), "bad-profile", "{entry}");
    }
}

/// Fail closed: an entry that could not be typed might have been the profile, so no entry typed for it means refusal, not default.
#[test]
fn an_untyped_entry_without_a_typed_profile_refuses() {
    let workflow = imported("    freesynergy.net:note: {a: b}");
    assert_eq!(workflow.metadata.untyped(), 1);
    let refused = fs_workflow_door::profile_of(&workflow).expect_err("untyped entry");
    assert_eq!(refused.detail(), "bad-profile");
}

/// No metadata entry at all: the shipped default.
#[test]
fn no_entry_at_all_is_the_default() {
    let workflow = imported("    freesynergy.net:for: Object");
    assert_eq!(workflow.metadata.untyped(), 0);
    assert_eq!(
        fs_workflow_door::profile_of(&workflow).expect("a profile"),
        ProfileRef::named("default").expect("a name")
    );
}

fn resolved(workflow: Workflow) -> Workflow {
    use fs_workflow_run::{ShippedLayer, WorkflowRecord};
    WorkflowRecord::shipped(ShippedLayer {
        workflow,
        version: None,
    })
    .resolve()
}

/// A4 M1: every load of the door RESOLVES the layers; the typed metadata must survive it, or a stored workflow that names a narrower
/// profile would run under the shipped DEFAULT (fail open).
#[test]
fn the_named_profile_survives_the_resolve() {
    let shipped = imported("    freesynergy.net:profile: narrow.one");
    let workflow = resolved(shipped.clone());
    assert_eq!(workflow.metadata, shipped.metadata);
    assert_eq!(
        fs_workflow_door::profile_of(&workflow).expect("a profile"),
        ProfileRef::named("narrow.one").expect("a name")
    );
}

#[test]
fn a_bad_profile_still_refuses_after_the_resolve() {
    for entry in [
        "    freesynergy.net:profile: 7",
        "    freesynergy.net:note: {a: b}",
    ] {
        let refused = fs_workflow_door::profile_of(&resolved(imported(entry))).expect_err(entry);
        assert_eq!(refused.detail(), "bad-profile", "{entry}");
    }
}

#[test]
fn the_binding_survives_the_resolve() {
    let shipped = imported("    freesynergy.net:for: Object\n    freesynergy.net:word: update");
    let binding = fs_workflow_run::ActionBinding::read(&resolved(shipped)).expect("a binding");
    assert_eq!(binding.kind.as_str(), "Object");
    assert_eq!(binding.word.as_str(), "update");
}

/// The bound command key is the kind in lower case, a dot, the word; a missing or half binding refuses and never guesses a word.
#[test]
fn the_bound_word_is_kind_dot_word_and_a_missing_binding_refuses() {
    let delete = imported("    freesynergy.net:for: Object\n    freesynergy.net:word: delete");
    assert_eq!(
        fs_workflow_door::bound_word_of(&delete).expect("a key"),
        "object.delete"
    );
    for text in [
        "    freesynergy.net:for: Object",
        "    freesynergy.net:word: delete",
        "    freesynergy.net:note: x",
    ] {
        let refused = fs_workflow_door::bound_word_of(&imported(text)).expect_err("no binding");
        assert_eq!(refused.detail(), "bad-binding");
    }
}
