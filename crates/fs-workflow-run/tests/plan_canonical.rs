//! The digest of a workflow is made of the canonical bytes of its plan: the same plan gives the same bytes, two plans that differ in any
//! part give different bytes, and the digest of a fixed plan never moves by accident (a golden value: a change of the format is a
//! decision, and it changes every stored digest).

mod support;

use fs_kernel_types::CheckedName as _;
use fs_workflow::Plan;
use fs_workflow::StepAnswer;
use fs_workflow_run::{WorkflowDigest, read_plan};
use support::parsed;

fn digest(steps: &str) -> WorkflowDigest {
    WorkflowDigest::of(&read_plan(&parsed(steps)).expect("a plan")).expect("a digest")
}

const CALL: &str = "  - one:\n      call: act:1.0.0@rec\n";

#[test]
fn the_same_plan_has_the_same_digest_every_time() {
    assert_eq!(digest(CALL), digest(CALL));
    assert_eq!(digest(CALL).as_str().len(), 64);
}

#[test]
fn a_changed_call_version_or_namespace_or_function_changes_the_digest() {
    let base = digest(CALL);
    for other in [
        "  - one:\n      call: act:1.0.1@rec\n",
        "  - one:\n      call: act:1.0.0@other\n",
        "  - one:\n      call: do:1.0.0@rec\n",
    ] {
        assert_ne!(base, digest(other), "{other}");
    }
}

#[test]
fn a_changed_step_id_or_order_or_count_changes_the_digest() {
    let two = "  - one:\n      call: act:1.0.0@rec\n  - two:\n      call: act:1.0.0@rec\n";
    let swapped = "  - two:\n      call: act:1.0.0@rec\n  - one:\n      call: act:1.0.0@rec\n";
    let renamed = "  - uno:\n      call: act:1.0.0@rec\n";
    assert_ne!(digest(CALL), digest(two));
    assert_ne!(digest(two), digest(swapped));
    assert_ne!(digest(CALL), digest(renamed));
}

#[test]
fn a_changed_argument_changes_the_digest_and_a_text_never_runs_into_the_next() {
    let a = "  - one:\n      call: act:1.0.0@rec\n      with:\n        ab: c\n";
    let b = "  - one:\n      call: act:1.0.0@rec\n      with:\n        a: bc\n";
    let none = CALL;
    assert_ne!(
        digest(a),
        digest(b),
        "the split between the name and the value counts"
    );
    assert_ne!(digest(a), digest(none));
}

fn switch_to(target: &str, wanted: &str) -> String {
    format!(
        "  - first:\n      call: x:1.0.0@yes\n  - gate:\n      switch:\n        - ok:\n            when: '${{ $context.first.answer == \"{wanted}\" }}'\n            then: {target}\n  - second:\n      call: x:1.0.0@yes\n"
    )
}

#[test]
fn a_changed_case_test_or_target_changes_the_digest() {
    let base = digest(&switch_to("second", "yes"));
    assert_ne!(
        base,
        digest(&switch_to("end", "yes")),
        "the target of a case counts"
    );
    assert_ne!(
        base,
        digest(&switch_to("second", "no")),
        "the answer a case tests counts"
    );
}

#[test]
fn a_set_value_and_its_type_change_the_digest() {
    let set = |value: &str| format!("  - keep:\n      set:\n        n: {value}\n");
    assert_ne!(digest(&set("1")), digest(&set("2")));
    assert_ne!(
        digest(&set("1")),
        digest(&set("\"1\"")),
        "a whole number and a text of the same digits differ"
    );
}

#[test]
fn the_digest_of_a_fixed_plan_is_a_golden_value() {
    // 64 hex characters of SHA-256 over the canonical bytes of CALL, format `fs-workflow-plan/2`. If this row fails after a change of
    // plan_canonical.rs, the format changed: raise the number in FORMAT and write the new value here, knowingly.
    assert_eq!(
        digest(CALL).as_str(),
        "aad84c2a1fe30983f8214747b72368213efb4e5b314a6a10d2f1fc9052237550"
    );
}

/// The WIDE golden row: one plan that holds every typed part that writes itself (all three argument kinds, a switch with an answer test, a
/// field test with equals, not equals and at least, an `&&`, a default, `goto` and `end`, a `set` with a literal and with a context
/// reference). Its digest was first taken at 811cb60f, BEFORE the typed parts wrote themselves, and held through that move (format /1: 9630bae4...); it was renewed knowingly when the binding keys joined the bytes (format /2).
fn wide_plan() -> Plan {
    use fs_kernel_types::CheckedName as _;
    use fs_workflow::{Case, Compare, FieldName, MetadataValue, Next, StepId, Test};

    let steps = concat!(
        "  - one:\n      call: act:1.0.0@rec\n      with:\n        lit: hello\n        who: '${ .input.repo }'\n        prev: '${ $context.one.n }'\n",
        "  - gate:\n      switch:\n        - yes:\n            when: '${ $context.one.answer == \"yes\" }'\n            then: keep\n",
        "        - big:\n            when: '${ $context.one.n >= 3 && $context.one.out == \"hello\" }'\n            then: end\n",
        "        - other:\n            when: '${ $context.one.out != \"x\" }'\n            then: one\n",
        "  - keep:\n      set:\n        n: 7\n",
        "  - copy:\n      set:\n        m: '${ $context.one.n }'\n      then: end\n",
    );
    let mut plan = read_plan(&parsed(steps)).expect("a plan");
    let step = |text: &str| StepId::parse(text).expect("a step id");
    let field = |text: &str| FieldName::parse(text).expect("a field name");
    let gate = plan
        .steps
        .iter_mut()
        .find(|s| s.id == step("gate"))
        .expect("the gate");
    gate.cases.push(Case {
        test: Test::And(vec![
            Test::Answer {
                of: step("one"),
                on: StepAnswer::Open,
            },
            Test::Field {
                of: step("one"),
                field: field("ready"),
                compare: Compare::Equals(MetadataValue::Flag(true)),
                default: Some(MetadataValue::Flag(false)),
            },
            Test::Answer {
                of: step("one"),
                on: StepAnswer::No,
            },
        ]),
        then: Next::Continue,
    });
    plan
}

#[test]
fn the_digest_of_a_wide_plan_is_a_golden_value() {
    assert_eq!(
        WorkflowDigest::of(&wide_plan()).expect("a digest").as_str(),
        "70b8adb8b5735ec63c1756dd67b8126d614141fd06ad918e88aa1b95492266a3"
    );
}

/// WV-3 head B: the document keys that bind a workflow to a word are part of the bytes. A plan with no binding writes four "absent" tags
/// right after its name; a stored workflow whose `for`, `kind`, `word` or `variant` changes never keeps its digest, so a resumed run
/// never continues under another binding.
fn bound(
    program: Option<&str>,
    kind: Option<&str>,
    word: Option<&str>,
    variant: Option<&str>,
) -> WorkflowDigest {
    let mut plan = read_plan(&parsed(CALL)).expect("a plan");
    plan.binding.program = program.map(str::to_owned);
    plan.binding.kind = kind.map(str::to_owned);
    plan.binding.word = word.map(str::to_owned);
    plan.binding.variant = variant.map(str::to_owned);
    WorkflowDigest::of(&plan).expect("a digest")
}

#[test]
fn the_binding_is_written_right_after_the_name() {
    let plan = read_plan(&parsed(CALL)).expect("a plan");
    let bytes = plan.canonical().expect("bytes");
    let mut head = Vec::new();
    for text in ["fs-workflow-plan/2", plan.name.as_str()] {
        head.extend_from_slice(&(text.len() as u64).to_be_bytes());
        head.extend_from_slice(text.as_bytes());
    }
    assert!(bytes.starts_with(&head), "format, then the name");
    assert_eq!(
        &bytes[head.len()..head.len() + 4],
        [0, 0, 0, 0],
        "four absent keys"
    );
    let mut with_kind = plan.clone();
    with_kind.binding.kind = Some("Object".to_owned());
    let kind_bytes = with_kind.canonical().expect("bytes");
    // for (0), kind (1 + length + text), word (0), variant (0)
    assert_eq!(kind_bytes[head.len()], 0);
    assert_eq!(kind_bytes[head.len() + 1], 1);
    assert_eq!(
        &kind_bytes[head.len() + 2..head.len() + 10],
        6u64.to_be_bytes()
    );
    assert_eq!(&kind_bytes[head.len() + 10..head.len() + 16], b"Object");
}

#[test]
fn a_changed_binding_key_changes_the_digest() {
    let base = bound(Some("p"), Some("Object"), Some("delete"), Some("direct"));
    assert_eq!(
        base,
        bound(Some("p"), Some("Object"), Some("delete"), Some("direct")),
        "the same keys, the same digest"
    );
    for other in [
        bound(Some("q"), Some("Object"), Some("delete"), Some("direct")),
        bound(Some("p"), Some("Entry"), Some("delete"), Some("direct")),
        bound(Some("p"), Some("Object"), Some("restore"), Some("direct")),
        bound(Some("p"), Some("Object"), Some("delete"), Some("confirmed")),
        bound(None, Some("Object"), Some("delete"), Some("direct")),
        bound(Some("p"), Some("Object"), Some("delete"), None),
    ] {
        assert_ne!(base, other);
    }
    assert_ne!(
        bound(Some("x"), None, None, None),
        bound(None, Some("x"), None, None),
        "the same text under another key differs"
    );
}

#[test]
fn the_binding_is_read_from_the_document_keys() {
    let text = "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: bound\n  version: 0.0.1\n  title: kit\n  metadata:\n    freesynergy.net:for: prog\n    freesynergy.net:kind: Object\n    freesynergy.net:word: delete\n    freesynergy.net:variant: confirmed\ndo:\n  - one:\n      call: act:1.0.0@rec\n";
    let workflow = fs_workflow_import_swf::Walker
        .walk(text, "bound.yaml")
        .expect("a workflow")
        .workflow;
    let plan = read_plan(&workflow).expect("a plan");
    assert_eq!(plan.binding.program.as_deref(), Some("prog"));
    assert_eq!(plan.binding.kind.as_deref(), Some("Object"));
    assert_eq!(plan.binding.word.as_deref(), Some("delete"));
    assert_eq!(plan.binding.variant.as_deref(), Some("confirmed"));
}
