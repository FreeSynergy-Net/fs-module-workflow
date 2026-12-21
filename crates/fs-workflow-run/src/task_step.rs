//! Pattern: Value Object – one step of a workflow as the runner reads it: its task key and the parts that key needs.

use fs_interfaces::module::Value;
use fs_kernel_decision::Answer;
use fs_workflow::{CallRef, StepId, StepKindWord};

/// Pattern: Value Object (closed set of two) – where the run goes after a step: to a named step of the same workflow, or to its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Continue at this step.
    Goto(StepId),
    /// The workflow is finished.
    End,
}

/// One branch of a `switch`: when the named step answered `on`, go `then`. There is no expression language: the only thing a
/// `switch` looks at is the [`Answer`] of an earlier step (`yes` / `no` / `open`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    /// The earlier step whose answer is read.
    pub of: StepId,
    /// The answer this branch is for.
    pub on: Answer,
    /// Where to go.
    pub then: Next,
}

/// Pattern: Value Object – a step in the shape the runner needs. Built from an `fs_workflow::Step` plus the parts that step keeps
/// as `foreign` today (arguments, the ids of a `do`, the cases of a `switch`); slice S2 gives the kind `steps` those fields.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TaskStep {
    /// The id of the step.
    pub id: StepId,
    /// The task key; the registry finds the object by it.
    pub key: StepKindWord,
    /// `call`: what is called.
    pub call: Option<CallRef>,
    /// `call`: the arguments, by field name.
    pub with: Vec<Value>,
    /// `do`: the steps of the sequence, in order.
    pub body: Vec<StepId>,
    /// `switch`: the branches, first match wins; no match ends the run as refused.
    pub cases: Vec<Case>,
}

impl TaskStep {
    /// Reads the step of a workflow.
    ///
    /// Must: take the task key (`Step::kind_word`), the call and the parts of the step that S2 stores as fields; a step with no
    /// `kind_word` (a `Foreign` step) is refused here, so the run never starts on a part it cannot read.
    ///
    /// # Errors
    /// [`UnknownTask::Foreign`](crate::UnknownTask) when the step has no known task key.
    pub fn read(step: &fs_workflow::Step) -> Result<Self, crate::UnknownTask> {
        let _ = step;
        todo!("WR-S1: read the key, the call and the parts; a Foreign step is an UnknownTask")
    }
}
