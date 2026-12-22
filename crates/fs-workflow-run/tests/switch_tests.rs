//! Slice 2b (A2 + A3, 22.12.): the closed `Test` of a `switch` case over typed results.
//!
//! Rows: equals / not equals / at least route as written (`${ $context.<step>.<field> == "x" }`, `!=`, `>= 3`), `&&` joins field
//! tests, a field of another type REFUSES the run (R2, never coerced), a missing field refuses, the number of field tests is a budget
//! counter (a counter that is not listed allows none), and a decision call is still guarded by ANSWER tests (a field test cannot route
//! around it, M-b).

use std::cell::RefCell;
use std::rc::Rc;

use fs_interfaces::module::{Applied, Value};
use fs_interfaces::object::{Budget, Dispatch, Keyed, STEPS};
use fs_workflow::{CallRef, MetadataValue, Workflow};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{FakeLink, NoSource};
use fs_workflow_run::{
    CallTarget, CallTargets, Called, Calling, FieldName, Plan, RESULT_FIELD_BYTES, RESULT_FIELDS,
    RESULT_RUN_BYTES, RunOutcome, Runner, StepResult, TEST_TERMS, TaskRegistry,
};

const HEAD: &str =
    "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: ctx\n  version: 0.0.1\ndo:\n";

fn parsed(steps: &str) -> Workflow {
    Walker
        .walk(&format!("{HEAD}{steps}"), "ctx.yaml")
        .expect("a workflow")
        .workflow
}

fn name(text: &str) -> FieldName {
    FieldName::parse(text).expect("a field name")
}

/// Reports `out` (text), `n` (whole) and `f` (flag) on every call and notes the arguments it was given.
#[derive(Default)]
struct Reporter(RefCell<Vec<(String, String)>>);

struct Shared(Rc<Reporter>);

impl Keyed for Shared {
    fn key(&self) -> &'static str {
        "rec"
    }
}

impl CallTarget for Shared {
    fn call<'a>(&'a self, _c: &'a CallRef, w: &'a [Value], _l: &'a dyn Dispatch) -> Calling<'a> {
        self.0
            .0
            .borrow_mut()
            .extend(w.iter().map(|v| (v.path.clone(), v.text.clone())));
        Box::pin(async {
            let result = StepResult::none()
                .with(name("out"), MetadataValue::Text("hello".into()))
                .and_then(|r| r.with(name("n"), MetadataValue::Whole(3)))
                .and_then(|r| r.with(name("f"), MetadataValue::Flag(true)))
                .expect("distinct names");
            Ok(Called::applied(Applied::default()).with_result(result))
        })
    }
}

fn run_it(steps: &str, counters: &[(&str, u64)]) -> (RunOutcome, Vec<(String, String)>) {
    let plan = Plan::read(&parsed(steps)).expect("a plan");
    let registry = TaskRegistry::standard();
    let rec = Rc::new(Reporter::default());
    let mut targets = CallTargets::new();
    targets
        .register(Box::new(Shared(rec.clone())))
        .expect("one");
    let link = FakeLink::default();
    let mut all = vec![(STEPS, 10)];
    all.extend(counters.iter().copied());
    let report = block_on(
        Runner::new(&registry, &targets, &link, &NoSource, Budget::of(all)).run_plan(&plan),
    );
    let got = rec.0.borrow().clone();
    (report.outcome, got)
}

const COUNTERS: [(&str, u64); 4] = [
    (RESULT_FIELDS, 4),
    (RESULT_FIELD_BYTES, 64),
    (RESULT_RUN_BYTES, 256),
    (TEST_TERMS, 2),
];

/// One reports `out` = "hello", `n` = 3, `f` = true; the gate routes to `hit` when `when` holds, else to `miss`.
fn route(when: &str, counters: &[(&str, u64)]) -> (RunOutcome, Vec<(String, String)>) {
    let steps = format!(
        "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - first:\n            when: '${{ {when} }}'\n            then: hit\n        - rest:\n            when: '${{ $context.one.f == true }}'\n            then: miss\n  - hit:\n      call: act:1.0.0@rec\n      with:\n        mark: hit\n      then: end\n  - miss:\n      call: act:1.0.0@rec\n      with:\n        mark: miss\n"
    );
    run_it(&steps, counters)
}

fn marks(got: &[(String, String)]) -> Vec<&str> {
    got.iter()
        .filter(|(path, _)| path == "mark")
        .map(|(_, text)| text.as_str())
        .collect()
}

fn refusal_of(outcome: &RunOutcome) -> String {
    match outcome {
        RunOutcome::Refused { why, .. } => format!("{why:?}"),
        other => panic!("not refused: {other:?}"),
    }
}

/// Row `test.equals`: a text equals, and a text that differs falls to the next case.
#[test]
fn equals_routes_on_a_typed_field() {
    let (yes, got) = route("$context.one.out == \"hello\"", &COUNTERS);
    assert!(matches!(yes, RunOutcome::Finished), "{yes:?}");
    assert_eq!(marks(&got), ["hit"]);
    let (no, got) = route("$context.one.out == \"other\"", &COUNTERS);
    assert!(matches!(no, RunOutcome::Finished), "{no:?}");
    assert_eq!(marks(&got), ["miss"]);
}

/// Row `test.not-equals` and `test.at-least`.
#[test]
fn not_equals_and_at_least_route() {
    let (a, got) = route("$context.one.n != 4", &COUNTERS);
    assert!(matches!(a, RunOutcome::Finished), "{a:?}");
    assert_eq!(marks(&got), ["hit"]);
    let (b, got) = route("$context.one.n >= 3", &COUNTERS);
    assert!(matches!(b, RunOutcome::Finished), "{b:?}");
    assert_eq!(marks(&got), ["hit"]);
    let (c, got) = route("$context.one.n >= 4", &COUNTERS);
    assert!(matches!(c, RunOutcome::Finished), "{c:?}");
    assert_eq!(marks(&got), ["miss"]);
}

/// Row `test.and`: every part must hold.
#[test]
fn and_needs_every_part() {
    let (both, got) = route(
        "$context.one.out == \"hello\" && $context.one.n >= 3",
        &COUNTERS,
    );
    assert!(matches!(both, RunOutcome::Finished), "{both:?}");
    assert_eq!(marks(&got), ["hit"]);
    let (one, got) = route(
        "$context.one.out == \"hello\" && $context.one.n >= 9",
        &COUNTERS,
    );
    assert!(matches!(one, RunOutcome::Finished), "{one:?}");
    assert_eq!(marks(&got), ["miss"]);
}

/// Row `test.type-mismatch` (R2): a text compared to a whole REFUSES the run, nothing is coerced, and a later part of an `&&` is
/// judged even when an earlier one fails (no hidden branch).
#[test]
fn a_field_of_another_type_refuses_the_run() {
    let (outcome, got) = route("$context.one.n == \"3\"", &COUNTERS);
    assert!(refusal_of(&outcome).contains("another type"), "{outcome:?}");
    assert_eq!(marks(&got), Vec::<&str>::new());
    let (later, _) = route("$context.one.n >= 9 && $context.one.out >= 1", &COUNTERS);
    assert!(refusal_of(&later).contains("another type"), "{later:?}");
}

/// Row `test.missing-field`: a field the step did not report refuses (no default is invented).
#[test]
fn a_missing_field_refuses_the_run() {
    let (outcome, got) = route("$context.one.nothing == \"x\"", &COUNTERS);
    assert!(
        refusal_of(&outcome).contains("did not report"),
        "{outcome:?}"
    );
    assert_eq!(marks(&got), Vec::<&str>::new());
}

/// Row `test.terms-are-a-budget-counter`: a counter that is not listed allows no field test; two terms over a limit of one refuse.
#[test]
fn the_number_of_field_tests_is_a_budget_counter() {
    let without: Vec<_> = COUNTERS
        .iter()
        .copied()
        .filter(|(k, _)| *k != TEST_TERMS)
        .collect();
    let (none, _) = route("$context.one.n >= 3", &without);
    assert!(refusal_of(&none).contains("more field tests"), "{none:?}");
    let one: Vec<_> = COUNTERS
        .iter()
        .map(|&(k, v)| if k == TEST_TERMS { (k, 1) } else { (k, v) })
        .collect();
    let (two, _) = route("$context.one.n >= 3 && $context.one.out == \"hello\"", &one);
    assert!(refusal_of(&two).contains("more field tests"), "{two:?}");
}

/// Row `test.unknown-shape`: an expression outside the closed shapes is refused when the plan is read, never guessed.
#[test]
fn an_expression_outside_the_closed_shapes_is_refused_at_plan_time() {
    for bad in [
        "$context.one.n > 3",
        "$context.one.n >= three",
        "$context.one.n == 3 || $context.one.f == true",
        "$context.one.n",
    ] {
        let steps = format!(
            "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - first:\n            when: '${{ {bad} }}'\n            then: end\n"
        );
        assert!(Plan::read(&parsed(&steps)).is_err(), "{bad}");
    }
}

/// Row `result.rerun-replaces` (A3 card): a step that runs again replaces its own result, so a loop never counts its old bytes twice;
/// the run ends on the step budget, not on the byte limit of one live result.
#[test]
fn a_step_that_runs_again_does_not_count_its_old_result() {
    let steps = "  - one:\n      call: act:1.0.0@rec\n      then: one\n";
    let counters = [
        (RESULT_FIELDS, 4),
        (RESULT_FIELD_BYTES, 64),
        (RESULT_RUN_BYTES, 20),
    ];
    let (outcome, _) = run_it(steps, &counters);
    let why = refusal_of(&outcome);
    assert!(!why.contains("more bytes"), "{why}");
}

/// Row `test.field-tests-never-wait` (A2 M1): field tests that are all false over a plain call (which never asked) are refused for want of a
/// branch, never `Waiting` for an answer nobody gives.
#[test]
fn field_tests_over_a_plain_call_never_wait() {
    let steps = "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - first:\n            when: '${ $context.one.n >= 9 }'\n            then: end\n";
    let (outcome, _) = run_it(steps, &COUNTERS);
    assert!(!matches!(outcome, RunOutcome::Waiting(_)), "{outcome:?}");
    assert!(refusal_of(&outcome).contains("no case"), "{outcome:?}");
}

/// Row `test.field-step-must-dominate` (A2 M2, R1): a field test reads only a step that ran on EVERY path, checked before step one.
#[test]
fn a_field_test_over_a_skippable_step_is_refused_before_step_one() {
    let steps = "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - yes:\n            when: '${ $context.one.answer == \"yes\" }'\n            then: last\n  - mid:\n      call: act:1.0.0@rec\n  - last:\n      switch:\n        - any:\n            when: '${ $context.mid.n >= 1 }'\n            then: end\n";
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

/// Row `test.answer-is-reserved` (A2 M3): `answer` is the decision of a step. A target cannot report a field of that name, and only
/// `== <answer word>` reads it.
#[test]
fn the_word_answer_is_the_decision_and_nothing_else() {
    assert!(
        StepResult::none()
            .with(name("answer"), MetadataValue::Text("yes".into()))
            .is_none()
    );
    for bad in [
        "$context.one.answer != \"yes\"",
        "$context.one.answer >= 1",
        "$context.one.answer == 3",
    ] {
        let steps = format!(
            "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - first:\n            when: '${{ {bad} }}'\n            then: end\n"
        );
        assert!(Plan::read(&parsed(&steps)).is_err(), "{bad}");
    }
}

/// Card K1 (A2): a quoted literal that holds an operator is refused, never half-read.
#[test]
fn a_literal_holding_an_operator_is_refused() {
    let steps = "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - first:\n            when: '${ $context.one.out == \"a && b\" }'\n            then: end\n";
    assert!(Plan::read(&parsed(steps)).is_err());
}

/// Row `test.terms-before-step-one` (A4 K1): a case over the `test-terms` budget refuses the plan before step one, so no earlier step
/// has run (its effect would stand).
#[test]
fn an_over_budget_case_refuses_before_any_step_runs() {
    let one: Vec<_> = COUNTERS
        .iter()
        .map(|&(k, v)| if k == TEST_TERMS { (k, 1) } else { (k, v) })
        .collect();
    let (outcome, got) = route("$context.one.n >= 3 && $context.one.out == \"hello\"", &one);
    assert!(
        refusal_of(&outcome).contains("more field tests"),
        "{outcome:?}"
    );
    assert_eq!(
        got,
        Vec::<(String, String)>::new(),
        "refused before step one"
    );
}
