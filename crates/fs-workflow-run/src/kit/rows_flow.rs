//! Kit rows about the flow: `call`, `do`, `switch`, and `Open`.
//!
//! Pattern: Conformance Kit (table of rows) – the rows about the flow: `call`, `do`, `switch`, and `Open`.

use fs_kernel_interfaces::object::{Budget, STEPS};
use fs_kernel_types::CheckedName;
use fs_kernel_types::WorkflowName;

use super::exec::block_on;
use super::fake::{FakeLink, NoSource, call, id, targets};
use crate::{RunOutcome, RunReport, Runner, TaskRegistry};
use fs_workflow::{Case, Next, StepAnswer, Test};
use fs_workflow::{Plan, TaskStep};

pub(super) fn go(registry: &TaskRegistry, link: &FakeLink, steps: Vec<TaskStep>) -> RunReport {
    let plan = Plan::new(WorkflowName::parse("kit-run").expect("a name"), steps);
    let targets = targets();
    block_on(
        Runner::new(
            registry,
            &targets,
            link,
            &NoSource,
            Budget::of([(STEPS, 50)]),
        )
        .run_plan(&plan),
    )
}

pub(super) fn fs(step: &str, function: &str) -> TaskStep {
    TaskStep::call(id(step), call(&format!("{function}:1.0.0@fs")), vec![])
}

/// A `switch` over the answer of `of` with a branch for every answer.
pub(super) fn guard(step: &str, of: &str, yes: Next, no: Next, open: Next) -> TaskStep {
    let case = |on, then| Case {
        test: Test::Answer { of: id(of), on },
        then,
    };
    TaskStep::switch(
        id(step),
        vec![
            case(StepAnswer::Yes, yes),
            case(StepAnswer::No, no),
            case(StepAnswer::Open, open),
        ],
    )
}

pub(super) fn ask(step: &str, answer: &str) -> TaskStep {
    TaskStep::call(id(step), call(&format!("confirm:1.0.0@{answer}")), vec![])
}

/// Row `run.open-is-never-yes`: an operator answering `Open` ends the run as `Waiting` (with its reason) and the action after it
/// was NOT done (a decision is always guarded by a `switch`, see `check.decision-needs-switch`).
///
/// # Panics
/// When the row fails.
pub fn open_is_never_yes(registry: &TaskRegistry) {
    let link = FakeLink::default();
    let steps = vec![
        ask("c", "open"),
        guard("sw", "c", Next::Goto(id("act")), Next::End, Next::End),
        fs("act", "object.delete"),
    ];
    let report = go(registry, &link, steps);
    assert!(
        matches!(report.outcome, RunOutcome::Waiting(_)),
        "row run.open-is-never-yes: Open did not wait"
    );
    assert!(
        link.sent.borrow().is_empty(),
        "row run.open-is-never-yes: the action was done on Open"
    );
}

/// Row `call.refusal-stops-run`: a `Refusal` of a call ends the run as `Refused` at that step, with the trace up to it.
///
/// # Panics
/// When the row fails.
pub fn call_refusal_stops_run(registry: &TaskRegistry) {
    let link = FakeLink::default();
    link.refuse_from.set(1);
    let report = go(
        registry,
        &link,
        vec![fs("a", "object.create"), fs("b", "object.update")],
    );
    match &report.outcome {
        RunOutcome::Refused { at, .. } => assert_eq!(
            at.as_ref(),
            Some(&id("a")),
            "row call.refusal-stops-run: wrong step"
        ),
        _ => panic!("row call.refusal-stops-run: the run was not refused"),
    }
    assert_eq!(
        report.trace.len(),
        1,
        "row call.refusal-stops-run: no trace of the refused step"
    );
    assert_eq!(
        link.sent.borrow().len(),
        1,
        "row call.refusal-stops-run: the run went on"
    );
}

/// Row `switch.routes-by-answer`: yes and no go to their own next step; the step before the other branch is not run.
///
/// # Panics
/// When the row fails.
pub fn switch_routes_by_answer(registry: &TaskRegistry) {
    for (answer, expected) in [("yes", "object.create"), ("no", "object.update")] {
        let link = FakeLink::default();
        let steps = vec![
            ask("c", answer),
            guard(
                "sw",
                "c",
                Next::Goto(id("a")),
                Next::Goto(id("b")),
                Next::End,
            ),
            fs("a", "object.create").then(Next::End),
            fs("b", "object.update").then(Next::End),
        ];
        let report = go(registry, &link, steps);
        assert!(
            matches!(report.outcome, RunOutcome::Finished),
            "row switch.routes-by-answer: not finished"
        );
        assert_eq!(
            *link.sent.borrow(),
            [expected],
            "row switch.routes-by-answer: wrong branch for {answer}"
        );
    }
}

/// Row `do.runs-in-order`: a `do` runs its steps in order (members do not run a second time at the top) and stops at the first
/// step that is refused or waits.
///
/// # Panics
/// When the row fails.
pub fn do_runs_in_order(registry: &TaskRegistry) {
    let body = || vec![id("s1"), id("s2"), id("s3")];
    let steps = || {
        vec![
            TaskStep::sequence(id("d"), body()),
            fs("s1", "object.one"),
            fs("s2", "object.two"),
            fs("s3", "object.three"),
        ]
    };
    let link = FakeLink::default();
    assert!(
        matches!(go(registry, &link, steps()).outcome, RunOutcome::Finished),
        "row do.runs-in-order: not finished"
    );
    assert_eq!(
        *link.sent.borrow(),
        ["object.one", "object.two", "object.three"],
        "row do.runs-in-order: wrong order or repeated"
    );
    let link = FakeLink::default();
    link.refuse_from.set(2);
    let report = go(registry, &link, steps());
    assert!(
        matches!(report.outcome, RunOutcome::Refused { .. }),
        "row do.runs-in-order: a refusal did not stop the do"
    );
    assert_eq!(
        *link.sent.borrow(),
        ["object.one", "object.two"],
        "row do.runs-in-order: a step ran after the refusal"
    );
    let link = FakeLink::default();
    let waiting = vec![
        TaskStep::sequence(id("d"), vec![id("c"), id("sw"), id("s1")]),
        ask("c", "open"),
        guard("sw", "c", Next::Continue, Next::End, Next::End),
        fs("s1", "object.one"),
    ];
    assert!(
        matches!(go(registry, &link, waiting).outcome, RunOutcome::Waiting(_)),
        "row do.runs-in-order: Open did not stop the do"
    );
    assert!(
        link.sent.borrow().is_empty(),
        "row do.runs-in-order: a step ran after Open"
    );
}
