//! Pattern: Value Object – what a command asks the workflow host to start.

use fs_core_command::{ParamName, WorkflowName};
use fs_core_value::{CommandWord, ModuleName, ObjectId};

/// What to start: the workflow, the record it is about (if any) and its other inputs, in the order of the command (sorted by name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActStart {
    /// The workflow to run.
    pub workflow: WorkflowName,
    /// The record the action is about (`subject`), when the command names one.
    pub subject: Option<ObjectId>,
    /// The other inputs, as text.
    pub inputs: Vec<(ParamName, String)>,
    /// The word the start came through, when it did not name the workflow itself (the run record shows it).
    pub via: Option<ViaWord>,
}

/// The word that chose a workflow, and the setting of the caller that picked the variant (none: the declared default ran).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViaWord {
    /// The module of the word.
    pub module: ModuleName,
    /// The word.
    pub word: CommandWord,
    /// The setting that chose the workflow, as the binding names it; `None` when the declared default ran.
    pub setting: Option<String>,
}
