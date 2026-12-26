//! Slice 2 of the references (A2 + A3, 22.12.): `${ $context.<step>.<field> }`, a typed field an earlier step reported.
//!
//! Rows: the value arrives typed-then-text as data, a field not reported refuses, the step must dominate the reader (R1), the limits are
//! budget counters and over a limit the step is refused (M-d), a result is never shown by `Debug` (M-a), any initiator may read a result.

use std::cell::RefCell;
use std::rc::Rc;

use fs_kernel_interfaces::module::{Applied, Value};
use fs_kernel_interfaces::object::{Budget, Dispatch, Keyed, STEPS};
use fs_kernel_types::CheckedName as _;
use fs_workflow::FieldName;
use fs_workflow::{CallRef, MetadataValue, Workflow};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{FakeLink, NoSource};
use fs_workflow_run::{
    CallTarget, CallTargets, Called, Calling, RESULT_FIELD_BYTES, RESULT_FIELDS, RESULT_RUN_BYTES,
    RunOutcome, Runner, StepResult, TaskRegistry, read_plan,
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
    let plan = read_plan(&parsed(steps)).expect("a plan");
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

const ALL: [(&str, u64); 3] = [
    (RESULT_FIELDS, 4),
    (RESULT_FIELD_BYTES, 64),
    (RESULT_RUN_BYTES, 256),
];

const TWO: &str = "  - one:\n      call: act:1.0.0@rec\n  - two:\n      call: act:1.0.0@rec\n      with:\n        a: '${ $context.one.out }'\n        b: '${ $context.one.n }'\n        c: '${ $context.one.f }'\n";

fn refusal_of(outcome: &RunOutcome) -> String {
    match outcome {
        RunOutcome::Refused { why, .. } => format!("{why:?}"),
        other => panic!("not refused: {other:?}"),
    }
}

/// Row `ctx.reads-typed-fields`: text, whole and flag arrive as the text of the value (the door parses at its edge); any initiator reads.
#[test]
fn a_later_step_reads_what_an_earlier_one_reported() {
    let (outcome, got) = run_it(TWO, &ALL);
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    for want in [("a", "hello"), ("b", "3"), ("c", "true")] {
        assert!(
            got.contains(&(want.0.into(), want.1.into())),
            "{want:?} in {got:?}"
        );
    }
}

/// Row `ctx.missing-field`: a field the step did not report refuses, naming step and field.
#[test]
fn a_field_the_step_did_not_report_refuses() {
    let bad = TWO.replace("one.out", "one.nothing");
    let (outcome, _) = run_it(&bad, &ALL);
    let why = refusal_of(&outcome);
    assert!(why.contains("one") && why.contains("nothing"), "{why}");
}

/// Row `ctx.must-dominate` (R1): a step a `switch` can skip is no source; a step on every path is.
#[test]
fn only_a_step_on_every_path_can_be_read() {
    let flow = |read: &str| {
        format!(
            "  - one:\n      call: act:1.0.0@rec\n  - gate:\n      switch:\n        - yes:\n            when: '${{ $context.one.answer == \"yes\" }}'\n            then: last\n  - mid:\n      call: act:1.0.0@rec\n  - last:\n      call: act:1.0.0@rec\n      with:\n        v: '${{ $context.{read}.out }}'\n"
        )
    };
    let (skipped, got) = run_it(&flow("mid"), &ALL);
    assert!(
        refusal_of(&skipped).contains("does not always run"),
        "{skipped:?}"
    );
    assert_eq!(
        got,
        Vec::<(String, String)>::new(),
        "refused before step one"
    );
    let (ok, _) = run_it(&flow("one"), &ALL);
    assert!(matches!(ok, RunOutcome::Finished), "{ok:?}");
}

/// Row `ctx.later-step`: a step that comes after the reader is no source either.
#[test]
fn a_step_that_comes_later_cannot_be_read() {
    let later = "  - one:\n      call: act:1.0.0@rec\n      with:\n        v: '${ $context.two.out }'\n  - two:\n      call: act:1.0.0@rec\n";
    let (outcome, got) = run_it(later, &ALL);
    assert!(
        refusal_of(&outcome).contains("does not always run"),
        "{outcome:?}"
    );
    assert_eq!(got, Vec::<(String, String)>::new());
}

/// Row `ctx.limits` (M-d): each counter limits what a step may report; one that is not listed allows none; the step is refused.
#[test]
fn what_a_step_may_report_is_limited_by_the_budget() {
    for (counter, low) in [
        (RESULT_FIELDS, 2),
        (RESULT_FIELD_BYTES, 4),
        (RESULT_RUN_BYTES, 10),
    ] {
        let counters: Vec<(&str, u64)> = ALL
            .iter()
            .map(|&(c, v)| if c == counter { (c, low) } else { (c, v) })
            .collect();
        let (outcome, _) = run_it(TWO, &counters);
        let why = refusal_of(&outcome);
        assert!(why.contains("than the run may keep"), "{counter}: {why}");
        assert!(!why.contains("hello"), "never the value");
    }
    let (unlisted, _) = run_it(TWO, &[]);
    assert!(refusal_of(&unlisted).contains("than the run may keep"));
}

/// Row `ctx.debug-hides-values` (M-a): a result shows its field names in `Debug`, never the values.
#[test]
fn a_result_never_shows_its_values() {
    let result = StepResult::none()
        .with(name("out"), MetadataValue::Text("secret-text".into()))
        .expect("one field");
    let shown = format!("{result:?}");
    assert!(
        shown.contains("out") && !shown.contains("secret-text"),
        "{shown}"
    );
}

/// Row `ctx.no-second-value`: a step that reports a name twice keeps neither guess: the second is refused.
#[test]
fn a_field_reported_twice_is_not_taken() {
    let once = StepResult::none()
        .with(name("a"), MetadataValue::Whole(1))
        .expect("first");
    assert!(once.with(name("a"), MetadataValue::Whole(2)).is_none());
}

/// Row `ctx.reference-forms`: a context reference is the whole value, a checked step and field; anything else is refused.
#[test]
fn only_the_whole_context_reference_reads() {
    for bad in [
        "abc ${ $context.one.out }",
        "${ $context.one.out } x",
        "${ $context.one }",
        "${ $context.one.Out }",
        "${ $context.one.out.deep }x",
        "${ $context..out }",
    ] {
        let steps =
            format!("  - one:\n      call: act:1.0.0@rec\n      with:\n        v: '{bad}'\n");
        let walked = Walker
            .walk(&format!("{HEAD}{steps}"), "x.yaml")
            .expect("walks")
            .workflow;
        assert!(read_plan(&walked).is_err(), "{bad}");
    }
}

/// Row `ctx.live-bytes` (A3 K1): a step that ran again replaces its result; the run counts the live bytes, a loop does not exhaust it.
#[test]
fn a_step_that_runs_again_replaces_its_result_in_the_count() {
    let mut results = fs_workflow_run::Results::default();
    let id = fs_workflow::StepId::parse("loop").expect("an id");
    let one = |text: &str| {
        StepResult::none()
            .with(name("out"), MetadataValue::Text(text.into()))
            .expect("one field")
    };
    for _ in 0..1000 {
        results.note(id.clone(), one("12345678"));
    }
    assert_eq!(results.bytes(), 8, "the live result, not 1000 runs of it");
    results.note(id, one("12"));
    assert_eq!(results.bytes(), 2);
}
