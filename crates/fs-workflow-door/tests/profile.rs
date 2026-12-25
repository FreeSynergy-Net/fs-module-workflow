//! The profile of a workflow, read from the TYPED metadata the importer made once (and kept by the layer resolve): fail closed.
//!
//! Pattern: Specification asked over imported workflows; the door's own rows (the kit) are in `door.rs`.

use fs_kernel_interfaces::module::{CommandFacts, Declaration};
use fs_kernel_interfaces::object::{KindName, ProfileRef};
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::CommandKey;
use fs_workflow::Workflow;
use fs_workflow_door::OwnerTable;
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
    let workflow = imported("    freesynergy.net:kind: Object");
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
    let shipped = imported("    freesynergy.net:kind: Object\n    freesynergy.net:word: update");
    let binding = fs_workflow_run::ActionBinding::read(&resolved(shipped)).expect("a binding");
    assert_eq!(binding.kind.as_str(), "Object");
    assert_eq!(binding.word.as_str(), "update");
}

fn owner(kind: &str, key: &str, human_only: bool) -> (String, Declaration) {
    let facts = CommandFacts::new(
        CommandKey::parse(key).expect("a key"),
        KindName::parse(kind).expect("a kind"),
        "Delete",
    );
    let facts = if human_only {
        facts.for_people_only()
    } else {
        facts
    };
    (
        kind.to_owned(),
        Declaration::of(vec![facts]).expect("a declaration"),
    )
}

fn owners(list: &[(&str, &str, bool)]) -> OwnerTable {
    list.iter()
        .fold(OwnerTable::default(), |table, (kind, key, human_only)| {
            let (name, declaration) = owner(kind, key, *human_only);
            table.owning(&name, declaration)
        })
}

/// The key is found in the OWNER's declaration by the facts (kind + word), never built from the kind name: Entry is `files.delete`.
#[test]
fn the_bound_key_comes_from_the_owners_facts() {
    let flow = imported("    freesynergy.net:kind: Entry\n    freesynergy.net:word: delete");
    let table = owners(&[("Entry", "files.delete", true)]);
    let (key, _) = fs_workflow_door::bound_word_of(&flow, &table).expect("a key");
    assert_eq!(key, "files.delete");
}

/// No binding, no owner of the kind, no command for the word, or two: refused, nothing guessed.
#[test]
fn a_missing_binding_owner_or_word_refuses() {
    let table = owners(&[("Entry", "files.delete", true)]);
    let detail = |text: &str, table: &OwnerTable| {
        fs_workflow_door::bound_word_of(&imported(text), table)
            .map(|_| ())
            .expect_err("refused")
            .detail()
            .to_owned()
    };
    assert_eq!(
        detail("    freesynergy.net:kind: Entry", &table),
        "bad-binding"
    );
    assert_eq!(
        detail(
            "    freesynergy.net:kind: Other\n    freesynergy.net:word: delete",
            &table
        ),
        "no-owner"
    );
    assert_eq!(
        detail(
            "    freesynergy.net:kind: Entry\n    freesynergy.net:word: restore",
            &table
        ),
        "no-word"
    );
    let two = OwnerTable::default().owning(
        "Entry",
        Declaration::of(vec![
            CommandFacts::new(
                CommandKey::parse("files.delete").expect("a key"),
                KindName::parse("Entry").expect("a kind"),
                "Delete",
            ),
            CommandFacts::new(
                CommandKey::parse("trash.delete").expect("a key"),
                KindName::parse("Entry").expect("a kind"),
                "Delete",
            ),
        ])
        .expect("a declaration"),
    );
    assert_eq!(
        detail(
            "    freesynergy.net:kind: Entry\n    freesynergy.net:word: delete",
            &two
        ),
        "many-words"
    );
}

/// Two owners, one word: the facts of the kind's OWN owner decide (`human_only` there, open in the other declaration).
#[test]
fn the_facts_of_the_kinds_own_owner_decide() {
    let table = owners(&[
        ("Entry", "files.delete", true),
        ("Note", "notes.delete", false),
    ]);
    let entry = imported("    freesynergy.net:kind: Entry\n    freesynergy.net:word: delete");
    let (_, declaration) = fs_workflow_door::bound_word_of(&entry, &table).expect("an owner");
    assert!(declaration.get("files.delete").expect("facts").human_only);
    let note = imported("    freesynergy.net:kind: Note\n    freesynergy.net:word: delete");
    let (_, declaration) = fs_workflow_door::bound_word_of(&note, &table).expect("an owner");
    assert!(!declaration.get("notes.delete").expect("facts").human_only);
}

/// WV-3: the binding is the key `kind` and nothing else. A file in the old shape (`for` holding the kind, no `kind`) is refused, whatever
/// `for` holds; `for` is never read for the binding, so a program name in it cannot bind or unbind a word; a look-alike of the key
/// (another case, another namespace prefix) is no key at all.
#[test]
fn only_the_key_kind_binds_and_the_old_for_never_does() {
    let table = owners(&[("Entry", "files.delete", true)]);
    let detail = |text: &str| {
        fs_workflow_door::bound_word_of(&imported(text), &table)
            .map(|(key, _)| key)
            .map_err(|refusal| refusal.detail().to_owned())
    };
    assert_eq!(
        detail("    freesynergy.net:for: Entry\n    freesynergy.net:word: delete"),
        Err("bad-binding".to_owned()),
        "the old shape is refused, even though `for` holds a real kind"
    );
    assert_eq!(
        detail(
            "    freesynergy.net:for: Elsewhere\n    freesynergy.net:kind: Entry\n    freesynergy.net:word: delete"
        ),
        Ok("files.delete".to_owned()),
        "`for` (a program) never changes the binding"
    );
    for lookalike in [
        "    freesynergy.net:Kind: Entry",
        "    other.net:kind: Entry",
        "    'freesynergy.net:kind ': Entry",
    ] {
        assert_eq!(
            detail(&format!("{lookalike}\n    freesynergy.net:word: delete")),
            Err("bad-binding".to_owned()),
            "{lookalike}"
        );
    }
}

/// WV-3: a key written twice is refused by the reader, never resolved by keeping the last one.
#[test]
fn a_document_key_written_twice_is_refused() {
    use fs_workflow_import_swf::Walker;
    let text = "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: twice\n  version: 0.0.1\n  title: kit\n  metadata:\n    freesynergy.net:kind: Entry\n    freesynergy.net:kind: Other\n    freesynergy.net:word: delete\ndo:\n  - one:\n      call: act:1.0.0@rec\n";
    assert!(
        Walker.walk(text, "twice.yaml").is_err(),
        "a duplicate key must not read"
    );
}

/// WV-3 head B slice 4 (A3): the door's reader refuses a look-alike too, not only the plan read: a flow with a valid `kind` and `word`
/// plus a mistyped key does not bind at all.
#[test]
fn the_door_refuses_a_look_alike_beside_valid_keys() {
    let table = owners(&[("Entry", "files.delete", true)]);
    let good = "    freesynergy.net:kind: Entry\n    freesynergy.net:word: delete";
    assert!(fs_workflow_door::bound_word_of(&imported(good), &table).is_ok());
    for extra in [
        "    freesynergy.net:Variant: confirmed",
        "    x.org:word: restore",
        "    freesynergy.net:variant: [confirmed]",
        "    freesynergy.net:other: 1",
    ] {
        let flow = imported(&format!("{good}\n{extra}"));
        let refusal = fs_workflow_door::bound_word_of(&flow, &table).expect_err("refused");
        assert_eq!(refusal.detail(), "bad-binding", "{extra}");
    }
}
