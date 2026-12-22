//! Slice 1 of the `with` references (A2 + A4, 22.12.): `${ .input.<field> }`, the WHOLE value, nothing else.
//!
//! Rows: F1 whole value only, F2 the field name, F6 a value is never read again, F7 the initiator gate, F8 references only in `with`,
//! and the start check (the whole plan is resolved before the first step), F5 the per-step count from the budget.

use std::cell::RefCell;

use fs_interfaces::module::{Applied, Initiator, Value};
use fs_interfaces::object::{Budget, Dispatch, Keyed, STEPS};
use fs_workflow::{CallRef, Workflow};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{FakeLink, NoSource};
use fs_workflow_run::{
    CallTarget, CallTargets, Called, Calling, Plan, REFERENCES, RunOutcome, Runner, Subject,
    TaskRegistry, UnknownTask,
};

const HEAD: &str =
    "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: refs\n  version: 0.0.1\ndo:\n";

fn parsed(task: &str) -> Workflow {
    Walker
        .walk(&format!("{HEAD}  - one:\n{task}"), "refs.yaml")
        .expect("a workflow")
        .workflow
}

fn with(lines: &str) -> String {
    format!("      call: act:1.0.0@rec\n      with:\n{lines}")
}

/// A target that notes the arguments it was given (the values themselves, as the door would see them).
#[derive(Default)]
struct Rec(RefCell<Vec<(String, String)>>);

impl Keyed for Rec {
    fn key(&self) -> &'static str {
        "rec"
    }
}

impl CallTarget for Rec {
    fn call<'a>(&'a self, _c: &'a CallRef, w: &'a [Value], _l: &'a dyn Dispatch) -> Calling<'a> {
        self.0
            .borrow_mut()
            .extend(w.iter().map(|v| (v.path.clone(), v.text.clone())));
        Box::pin(async { Ok(Called::applied(Applied::default())) })
    }
}

/// The target the runner gets: it shares the recorder with the row.
struct Shared(std::rc::Rc<Rec>);
impl Keyed for Shared {
    fn key(&self) -> &'static str {
        "rec"
    }
}
impl CallTarget for Shared {
    fn call<'a>(&'a self, c: &'a CallRef, w: &'a [Value], l: &'a dyn Dispatch) -> Calling<'a> {
        self.0.call(c, w, l)
    }
}

fn run_it(
    task: &str,
    subject: Subject,
    by: Option<Initiator>,
    refs: u64,
) -> (RunOutcome, Vec<(String, String)>) {
    let plan = Plan::read(&parsed(task)).expect("a plan");
    let registry = TaskRegistry::standard();
    let rec = std::rc::Rc::new(Rec::default());
    let mut targets = CallTargets::new();
    targets
        .register(Box::new(Shared(rec.clone())))
        .expect("one");
    let link = FakeLink::default();
    let mut runner = Runner::new(
        &registry,
        &targets,
        &link,
        &NoSource,
        Budget::of([(STEPS, 5), (REFERENCES, refs)]),
    );
    if let Some(initiator) = by {
        runner = runner.started_by(initiator);
    }
    let report = block_on(runner.run_plan_with(&plan, subject));
    let got = rec.0.borrow().clone();
    (report.outcome, got)
}

fn subject(pairs: &[(&str, &str)]) -> Subject {
    pairs
        .iter()
        .fold(Subject::none(), |s, (k, v)| s.with_field(k, v))
}

fn refusal_of(outcome: &RunOutcome) -> String {
    match outcome {
        RunOutcome::Refused { why, .. } => format!("{why:?}"),
        other => panic!("not refused: {other:?}"),
    }
}

/// Row `ref.reads-the-field`: a reference resolves to the subject's field, passed as data.
#[test]
fn a_reference_arrives_as_the_value_of_the_field() {
    let (outcome, got) = run_it(
        &with("        title: '${ .input.title }'\n        fixed: x\n"),
        subject(&[("title", "Hello")]),
        Some(Initiator::Person),
        1,
    );
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    assert!(got.contains(&("title".into(), "Hello".into())));
    assert!(got.contains(&("fixed".into(), "x".into())));
}

/// Row `ref.value-never-reread` (F6): an input whose text is itself a reference arrives literally.
#[test]
fn an_input_that_looks_like_a_reference_is_not_read_again() {
    let (outcome, got) = run_it(
        &with("        title: '${ .input.title }'\n"),
        subject(&[("title", "${ .input.other }"), ("other", "secret")]),
        Some(Initiator::Person),
        1,
    );
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    // the subject's own fields travel as arguments too (as before this slice); `title` stays the text, not the value of `other`
    let title: Vec<_> = got.iter().filter(|(k, _)| k == "title").collect();
    assert_eq!(
        title,
        [&("title".to_owned(), "${ .input.other }".to_owned())]
    );
}

/// Row `ref.whole-value-only` (F1) and `ref.closed-names` (F2): text around a reference, a path, an index, another root are refused.
#[test]
fn only_the_whole_reference_with_a_plain_field_name_reads() {
    for bad in [
        "abc ${ .input.a }",
        "${ .input.a } def",
        "${ .input.a.b }",
        "${ .input.A }",
        "${ .input.a[0] }",
        "${ .input. }",
        "${ .other.a }",
        "${ $context.one.a }",
        "${ .input.a + 1 }",
    ] {
        let task = with(&format!("        v: '{bad}'\n"));
        let text = format!("{HEAD}  - one:\n{task}");
        let walked = Walker.walk(&text, "refs.yaml").expect("walks").workflow;
        assert!(
            matches!(
                Plan::read(&walked),
                Err(UnknownTask::BadPart { part: "with", .. })
            ),
            "{bad}"
        );
    }
}

/// Row `ref.only-in-with` (F8): a reference as the call itself is no call.
#[test]
fn a_reference_in_the_call_is_refused() {
    let task = "      call: '${ .input.target }'\n";
    let text = format!("{HEAD}  - one:\n{task}");
    let walked = Walker.walk(&text, "refs.yaml").expect("walks").workflow;
    let plan = Plan::read(&walked);
    assert!(
        plan.is_err() || plan.as_ref().is_ok_and(|p| p.steps[0].call.is_none()),
        "{plan:?}"
    );
}

/// Row `ref.not-a-person` (F7, M1): a run that no person started refuses ANY input reference: an AI, a module, an unknown seat and a
/// runner nobody told. The door's own `Initiator` is the type; only `Person` reads input.
#[test]
fn a_run_that_no_person_started_takes_no_reference() {
    for by in [
        Some(Initiator::Ai),
        Some(Initiator::Module),
        Some(Initiator::Unknown),
        None,
    ] {
        let (outcome, got) = run_it(
            &with("        title: '${ .input.title }'\n"),
            subject(&[("title", "Hello")]),
            by,
            1,
        );
        assert!(
            refusal_of(&outcome).contains("no person"),
            "{by:?}: {outcome:?}"
        );
        assert_eq!(
            got,
            Vec::<(String, String)>::new(),
            "{by:?}: nothing was sent"
        );
    }
}

/// Row `ref.start-check`: a missing field of the SECOND step refuses the run before the FIRST step has sent anything.
#[test]
fn a_missing_field_refuses_before_the_first_step() {
    let two = "      call: act:1.0.0@rec\n  - two:\n      call: act:1.0.0@rec\n      with:\n        t: '${ .input.missing }'\n";
    let (outcome, got) = run_it(
        two,
        subject(&[("title", "Hello")]),
        Some(Initiator::Person),
        1,
    );
    assert!(refusal_of(&outcome).contains("missing"), "{outcome:?}");
    assert_eq!(got, Vec::<(String, String)>::new(), "step one did not run");
}

/// Row `ref.count-from-budget` (F5): more references in one step than the budget lists are refused; no counter lists none.
#[test]
fn the_count_per_step_comes_from_the_budget() {
    let two = with("        a: '${ .input.a }'\n        b: '${ .input.b }'\n");
    let s = || subject(&[("a", "1"), ("b", "2")]);
    let (ok, _) = run_it(&two, s(), Some(Initiator::Person), 2);
    assert!(matches!(ok, RunOutcome::Finished), "{ok:?}");
    let (over, got) = run_it(&two, s(), Some(Initiator::Person), 1);
    assert!(
        refusal_of(&over).contains("more input references"),
        "{over:?}"
    );
    assert_eq!(got, Vec::<(String, String)>::new());
}
