//! Slice 2b, the `set` step (A2 S1-S4): one typed value kept in the run's own context under the step's id.
//!
//! Rows: a literal is typed by how it is written and read by a later step (text, whole, flag); a reference copies a typed result; the
//! reserved name `answer` and anything outside the closed shapes is refused when the plan is read; a `set` reads only a step that runs
//! before it on every path (R1); it counts against the result budgets (over a limit it refuses, never truncates); a `set` that runs again
//! replaces its own value and counts its bytes once; two steps may use one field name without clashing.

mod support;

use fs_workflow_run::{
    RESULT_FIELD_BYTES, RESULT_FIELDS, RESULT_RUN_BYTES, RunOutcome, TEST_TERMS, read_plan,
};
use support::{parsed, run_it};

const COUNTERS: [(&str, u64); 4] = [
    (RESULT_FIELDS, 4),
    (RESULT_FIELD_BYTES, 64),
    (RESULT_RUN_BYTES, 256),
    (TEST_TERMS, 2),
];

fn sent(got: &[(String, String)], path: &str) -> Vec<String> {
    got.iter()
        .filter(|(p, _)| p == path)
        .map(|(_, t)| t.clone())
        .collect()
}

fn refusal_of(outcome: &RunOutcome) -> String {
    match outcome {
        RunOutcome::Refused { why, .. } => format!("{why:?}"),
        other => panic!("not refused: {other:?}"),
    }
}

/// Row `set.literals-are-typed`: text, whole and flag are kept as written and arrive as text at the reader.
#[test]
fn a_set_keeps_a_typed_literal_for_a_later_step() {
    let steps = "  - a:\n      set:\n        who: hello\n  - b:\n      set:\n        n: 7\n  - c:\n      set:\n        ok: true\n  - use:\n      call: act:1.0.0@rec\n      with:\n        t: '${ $context.a.who }'\n        w: '${ $context.b.n }'\n        f: '${ $context.c.ok }'\n";
    let (outcome, got) = run_it(steps, &COUNTERS);
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    assert_eq!(sent(&got, "t"), ["hello"]);
    assert_eq!(sent(&got, "w"), ["7"]);
    assert_eq!(sent(&got, "f"), ["true"]);
}

/// Row `set.copies-a-typed-result`: a reference copies what an earlier step reported (the value stays typed: a whole can be tested).
#[test]
fn a_set_copies_a_typed_result_and_keeps_its_type() {
    let steps = "  - one:\n      call: act:1.0.0@rec\n  - copy:\n      set:\n        n: '${ $context.one.n }'\n  - gate:\n      switch:\n        - big:\n            when: '${ $context.copy.n >= 3 }'\n            then: hit\n  - hit:\n      call: act:1.0.0@rec\n      with:\n        mark: hit\n";
    let (outcome, got) = run_it(steps, &COUNTERS);
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    assert_eq!(sent(&got, "mark"), ["hit"]);
}

/// Row `set.closed-shapes`: other shapes are refused when the plan is read.
#[test]
fn a_set_outside_the_closed_shapes_is_refused_at_plan_time() {
    for bad in [
        "set:\n        answer: yes",
        "set:\n        a: 1\n        b: 2",
        "set:\n        a: 1.5",
        "set:\n        a: [1]",
        "set:\n        a: '${ .input.x }'",
        "set:\n        a: 'x ${ $context.one.n }'",
        "set: hello",
        "set:\n        a: '${ $context.one.answer }'",
    ] {
        let steps = format!("  - one:\n      call: act:1.0.0@rec\n  - s:\n      {bad}\n");
        assert!(read_plan(&parsed(&steps)).is_err(), "{bad}");
    }
}

/// Row `set.must-dominate` (R1): a `set` copies only from a step that ran before on every path, refused before step one.
#[test]
fn a_set_over_a_skippable_step_is_refused_before_step_one() {
    let steps = "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - yes:\n            when: '${ $context.one.answer == \"yes\" }'\n            then: last\n  - mid:\n      call: act:1.0.0@rec\n  - last:\n      set:\n        n: '${ $context.mid.n }'\n";
    let (outcome, got) = run_it(steps, &COUNTERS);
    assert!(
        refusal_of(&outcome).contains("does not always run"),
        "{outcome:?}"
    );
    assert_eq!(
        got,
        Vec::<(String, String)>::new(),
        "refused before step one"
    );
}

/// Row `set.budget`: a value over the field-bytes budget refuses, never truncates; a counter that is not listed allows none.
#[test]
fn a_set_counts_against_the_result_budgets() {
    let steps = "  - a:\n      set:\n        who: hello\n";
    let small = [
        (RESULT_FIELDS, 4),
        (RESULT_FIELD_BYTES, 3),
        (RESULT_RUN_BYTES, 256),
    ];
    let (over, _) = run_it(steps, &small);
    assert!(refusal_of(&over).contains("longer field"), "{over:?}");
    let (none, _) = run_it(steps, &[]);
    assert!(refusal_of(&none).contains("more fields"), "{none:?}");
}

/// Row `set.rerun-replaces` (A2 S3): a `set` in a loop replaces its own value and counts its bytes once (the run ends on the step budget,
/// not on the byte budget of one live value).
#[test]
fn a_set_that_runs_again_replaces_its_own_value() {
    let steps = "  - a:\n      set:\n        who: hello\n      then: a\n";
    let tight = [
        (RESULT_FIELDS, 4),
        (RESULT_FIELD_BYTES, 64),
        (RESULT_RUN_BYTES, 8),
    ];
    let (outcome, _) = run_it(steps, &tight);
    assert!(!refusal_of(&outcome).contains("more bytes"), "{outcome:?}");
}

/// Row `set.names-do-not-clash` (A2 S3): two steps may keep one field name; each lives under its own step id.
#[test]
fn two_steps_may_use_one_field_name() {
    let steps = "  - a:\n      set:\n        v: first\n  - b:\n      set:\n        v: second\n  - use:\n      call: act:1.0.0@rec\n      with:\n        x: '${ $context.a.v }'\n        y: '${ $context.b.v }'\n";
    let (outcome, got) = run_it(steps, &COUNTERS);
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    assert_eq!(
        (sent(&got, "x"), sent(&got, "y")),
        (vec!["first".to_owned()], vec!["second".to_owned()])
    );
}

/// Row `set.only-on-a-set-step` (A2 K2): a `set` beside a `call` is refused, and a `set` step without its part is refused.
#[test]
fn a_set_part_belongs_to_a_set_step_only() {
    for bad in ["call: act:1.0.0@rec\n      set:\n        a: 1", "set: {}"] {
        let steps = format!("  - s:\n      {bad}\n");
        assert!(read_plan(&parsed(&steps)).is_err(), "{bad}");
    }
}
