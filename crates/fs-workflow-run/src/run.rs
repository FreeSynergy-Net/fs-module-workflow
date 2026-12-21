//! Pattern: Memento – the state of one run: what each step answered and what the door applied. Plain data, no rights.

use std::collections::BTreeMap;

use fs_interfaces::module::Applied;
use fs_interfaces::object::{Budget, Trail};
use fs_kernel_decision::Answer;
use fs_workflow::{StepId, Workflow};

/// The answers of the steps that ran, by step id (what a `switch` reads).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answers(BTreeMap<StepId, Answer>);

impl Answers {
    /// The answer of a step; a step that did not run answers `Open`, never `Yes`.
    #[must_use]
    pub fn of(&self, step: &StepId) -> Answer {
        self.0.get(step).copied().unwrap_or(Answer::Open)
    }

    /// Notes the answer of a step.
    pub fn note(&mut self, step: StepId, answer: Answer) {
        self.0.insert(step, answer);
    }
}

/// Pattern: Memento – one run of one workflow. The limits are a [`Budget`] (steps, seconds, depth: counters are data); the
/// [`Trail`] guards workflows that call workflows.
#[derive(Debug)]
#[must_use]
pub struct Run {
    /// Which workflow runs.
    pub workflow: fs_workflow::WorkflowName,
    /// The answers so far.
    pub answers: Answers,
    /// What the door applied so far, in order (undo = reverting these units, which the host keeps).
    pub applied: Vec<Applied>,
    /// The limits of this run.
    pub budget: Budget,
    /// The workflows above this run.
    pub trail: Trail,
}

impl Run {
    /// A run of `workflow` with `budget`, nothing done yet.
    pub fn begin(workflow: &Workflow, budget: Budget, trail: Trail) -> Self {
        let _ = (workflow, budget, trail);
        todo!("WR-S1: name, empty answers, empty applied")
    }
}
