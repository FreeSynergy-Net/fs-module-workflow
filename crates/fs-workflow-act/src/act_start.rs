//! Pattern: Value Object – what a command asks the workflow host to start.

use fs_core_command::{ParamName, WorkflowName};
use fs_core_value::ObjectId;

/// What to start: the workflow, the record it is about (if any) and its other inputs, in the order of the command (sorted by name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActStart {
    /// The workflow to run.
    pub workflow: WorkflowName,
    /// The record the action is about (`subject`), when the command names one.
    pub subject: Option<ObjectId>,
    /// The other inputs, as text.
    pub inputs: Vec<(ParamName, String)>,
}
