//! The digest of a workflow is made of the canonical bytes of its plan: the same plan gives the same bytes, two plans that differ in any
//! part give different bytes, and the digest of a fixed plan never moves by accident (a golden value: a change of the format is a
//! decision, and it changes every stored digest).

mod support;

use fs_workflow_run::{Plan, WorkflowDigest};
use support::parsed;

fn digest(steps: &str) -> WorkflowDigest {
    WorkflowDigest::of(&Plan::read(&parsed(steps)).expect("a plan")).expect("a digest")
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
    // 64 hex characters of SHA-256 over the canonical bytes of CALL, format `fs-workflow-plan/1`. If this row fails after a change of
    // plan_canonical.rs, the format changed: raise the number in FORMAT and write the new value here, knowingly.
    assert_eq!(
        digest(CALL).as_str(),
        "1fade39e20457ef50cc50762de8a34c724d5421ba3f60614a9687c8630a17c46"
    );
}

/// The WIDE golden row: one plan that holds every typed part that writes itself (all three argument kinds, a switch with an answer test, a
/// field test with equals, not equals and at least, an `&&`, a default, `goto` and `end`, a `set` with a literal and with a context
/// reference). Its digest was taken BEFORE the typed parts wrote themselves (at 811cb60f) and must not move.
fn wide_plan() -> Plan {
    use fs_kernel_decision::Answer;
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
    let mut plan = Plan::read(&parsed(steps)).expect("a plan");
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
                on: Answer::Open,
            },
            Test::Field {
                of: step("one"),
                field: field("ready"),
                compare: Compare::Equals(MetadataValue::Flag(true)),
                default: Some(MetadataValue::Flag(false)),
            },
            Test::Answer {
                of: step("one"),
                on: Answer::No,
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
        "9630bae49a3c06fde6a04a2ba7300f8b4ef17f7d6b40801ad43472245b320056"
    );
}
