//! Pattern: Result Object – how a run ended, and the trail of it for the component (history = the run).

use fs_kernel_decision::{Answer, Pending};
use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_types::WorkflowName;
use fs_workflow::{StepId, StepKindWord};

/// How a run ended. A closed set of three: the logic over it stands here.
#[derive(Debug)]
#[must_use]
pub enum RunOutcome {
    /// Every step ran to the end.
    Finished,
    /// An operator said `Open`: the action was NOT done; the reason is kept. The run can be started again when it answers
    /// (resumable runs are a later card, object-layer step 5).
    Waiting(Pending),
    /// A step was refused (by the door, an operator, or the limits of the run); the steps before it were applied.
    Refused {
        /// The step (none when the workflow could not be read or started).
        at: Option<StepId>,
        /// Why.
        why: Box<Refusal>,
    },
}

/// One step that ran, for the trail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepTrace {
    /// The step.
    pub step: StepId,
    /// Its task key.
    pub key: StepKindWord,
    /// The answer, when the step asked one.
    pub answer: Option<Answer>,
}

/// Pattern: Result Object – what comes back to the component: the outcome, the trail, and what the door applied.
#[derive(Debug)]
#[must_use]
pub struct RunReport {
    /// The workflow that ran.
    pub workflow: WorkflowName,
    /// How it ended.
    pub outcome: RunOutcome,
    /// The steps that ran, in order.
    pub trace: Vec<StepTrace>,
    /// What the door applied, in order (each one undo unit).
    pub applied: Vec<Applied>,
}
