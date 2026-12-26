//! Kit row about the plan-time guard of decisions.
//!
//! Pattern: Conformance Kit (table of rows) – the row about the plan-time guard of decisions.

use fs_kernel_types::CheckedName;
use fs_kernel_types::WorkflowName;

use super::fake::{FakeLink, id, targets};
use super::rows_flow::{ask, fs, go, guard};
use crate::{RunOutcome, TaskRegistry, UnknownTask};
use fs_workflow::{Case, Next, StepAnswer, Test};
use fs_workflow::{Plan, TaskStep};

/// Row `check.decision-needs-switch`: a decision call (an operator) must be followed at once by a `switch` with a branch for yes, no
/// AND open; otherwise `check` refuses the plan and nothing runs. A call that is not a decision is not asked for a `switch`.
///
/// # Panics
/// When the row fails.
pub fn decision_needs_switch(registry: &TaskRegistry) {
    let targets = targets();
    let plan = |steps| Plan::new(WorkflowName::parse("kit-run").expect("a name"), steps);
    let bare = plan(vec![ask("c", "yes"), fs("act", "object.delete")]);
    assert!(
        matches!(
            registry.check(&bare, &targets),
            Err(UnknownTask::DecisionNotSwitched { .. })
        ),
        "row check.decision-needs-switch: a decision without a switch was accepted"
    );
    let link = FakeLink::default();
    let report = go(registry, &link, bare.steps);
    assert!(
        matches!(report.outcome, RunOutcome::Refused { .. }),
        "row check.decision-needs-switch: it ran"
    );
    assert!(
        link.sent.borrow().is_empty(),
        "row check.decision-needs-switch: a command was sent"
    );
    let case = |on| Case {
        test: Test::Answer { of: id("c"), on },
        then: Next::End,
    };
    let partial = vec![
        ask("c", "yes"),
        TaskStep::switch(id("sw"), vec![case(StepAnswer::Yes), case(StepAnswer::No)]),
    ];
    assert!(
        matches!(
            registry.check(&plan(partial), &targets),
            Err(UnknownTask::DecisionUncovered {
                answer: StepAnswer::Open,
                ..
            })
        ),
        "row check.decision-needs-switch: a switch without an open branch was accepted"
    );
    let full = vec![
        ask("c", "yes"),
        guard("sw", "c", Next::Goto(id("act")), Next::End, Next::End),
        fs("act", "object.delete"),
    ];
    assert!(
        registry.check(&plan(full), &targets).is_ok(),
        "row check.decision-needs-switch: a guarded decision was refused"
    );
    let commands = plan(vec![fs("a", "object.one"), fs("b", "object.two")]);
    assert!(
        registry.check(&commands, &targets).is_ok(),
        "row check.decision-needs-switch: a plain command call was refused"
    );
}
