//! Kit rows about the flow: `call`, `do`, `switch`, and `Open`.

use fs_interfaces::object::{Budget, STEPS};
use fs_kernel_decision::Answer;
use fs_types::CheckedName;
use fs_workflow::WorkflowName;

use super::exec::block_on;
use super::fake::{FakeLink, NoSource, call, id, targets};
use crate::{Case, Next, Plan, RunOutcome, RunReport, Runner, TaskRegistry, TaskStep};

fn go(registry: &TaskRegistry, link: &FakeLink, steps: Vec<TaskStep>) -> RunReport {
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

fn fs(step: &str, function: &str) -> TaskStep {
    TaskStep::call(id(step), call(&format!("{function}:1.0.0@fs")), vec![])
}

fn ask(step: &str, answer: &str) -> TaskStep {
    TaskStep::call(id(step), call(&format!("confirm:1.0.0@{answer}")), vec![])
}

/// Row `run.open-is-never-yes`: an operator answering `Open` ends the run as `Waiting` (with its reason) and the action after it
/// was NOT done, with a `switch` after it or without.
///
/// # Panics
/// When the row fails.
pub fn open_is_never_yes(registry: &TaskRegistry) {
    let link = FakeLink::default();
    let report = go(
        registry,
        &link,
        vec![ask("c", "open"), fs("act", "object.delete")],
    );
    assert!(
        matches!(report.outcome, RunOutcome::Waiting(_)),
        "row run.open-is-never-yes: Open did not wait"
    );
    let cases = vec![Case {
        of: id("c"),
        on: Answer::Yes,
        then: Next::Goto(id("act")),
    }];
    let report = go(
        registry,
        &link,
        vec![
            ask("c", "open"),
            TaskStep::switch(id("sw"), cases),
            fs("act", "object.delete"),
        ],
    );
    assert!(
        matches!(report.outcome, RunOutcome::Waiting(_)),
        "row run.open-is-never-yes: a switch took Open as yes"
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
        let cases = vec![
            Case {
                of: id("c"),
                on: Answer::Yes,
                then: Next::Goto(id("a")),
            },
            Case {
                of: id("c"),
                on: Answer::No,
                then: Next::Goto(id("b")),
            },
        ];
        let steps = vec![
            ask("c", answer),
            TaskStep::switch(id("sw"), cases),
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
        TaskStep::sequence(id("d"), vec![id("c"), id("s1")]),
        ask("c", "open"),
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
