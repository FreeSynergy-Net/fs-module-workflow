//! Pattern: Value Object – what a run leaves behind: a header and one record per step.

use fs_core_command::{CommandAnswer, WorkflowName};
use fs_core_value::{CommandWord, ModuleName, Reference};

use fs_workflow_act::ViaWord;

use crate::PlanDigest;

/// Where a run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    /// Steps remain.
    Running,
    /// Every step was answered.
    Done,
    /// A step was refused, or could not be sent: the run ended there.
    Refused,
}

/// The header of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunHeader {
    /// The workflow that runs.
    pub workflow: WorkflowName,
    /// The digest of the plan it runs.
    pub digest: PlanDigest,
    /// Who started it (the caller of the verified call).
    pub initiator: Reference,
    /// The word and the setting that chose this workflow, when the start came through a word; `None` for a start by name.
    pub via: Option<ViaWord>,
}

/// What a step came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepOutcome {
    /// The module answered (this includes a refusal in the answer).
    Answered(CommandAnswer),
    /// The call did not get an answer (the wire failed); the code is stable.
    NotSent(&'static str),
    /// The module answered with an output of kind secret: the value is not written into the record (a later step that reads it is
    /// refused with `secret-in-reference`).
    SecretWithheld,
    /// A reference could not be resolved from the answers so far, so nothing was sent for this step: `code` is `unresolved-reference`
    /// or `secret-in-reference`, `from` is the 1-based position of the step whose answer was read and `field` the field asked for.
    Unresolved {
        /// The stable code.
        code: &'static str,
        /// The 1-based position of the step whose answer was read.
        from: u32,
        /// The field asked for, as written.
        field: String,
    },
}

/// One step of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRecord {
    /// 1-based position.
    pub position: u32,
    /// The module called.
    pub module: ModuleName,
    /// The word called.
    pub word: CommandWord,
    /// What came of it.
    pub outcome: StepOutcome,
}
