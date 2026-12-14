//! Pattern: Value Object (a closed refusal) – what a workflow refuses when a step is added.

use crate::StepId;

/// The refusals of [`Workflow::add_step`](crate::Workflow::add_step).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WorkflowProblem {
    /// A step with this id is already in the list.
    DuplicateStep(StepId),
}

impl std::fmt::Display for WorkflowProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateStep(id) => write!(f, "workflow.duplicate-step: {id}"),
        }
    }
}

impl std::error::Error for WorkflowProblem {}
