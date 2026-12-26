//! Pattern: Value Object – the rows of a workflow as the object host serves them: the record and its part tables, already typed at the edge.
//!
//! The host's items are plain columns; the adapter that reads them turns each column into the type named here (a reference text into a
//! typed source, a kebab text into a name). This crate parses no text of its own: a row that arrives here holds typed values only.
//! The order of every `Vec` is the order key of the rows, in the order the host served them.

use fs_core_command::{ParamName, WorkflowName};
use fs_core_value::{CommandWord, ModuleName, ProgramName};

/// Where an argument gets its value (the typed form of the `kind`, `literal` and `ref` columns of an `argument` row).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceRow {
    /// A text written in the workflow.
    Literal(String),
    /// The subject of the run (`.subject`).
    Subject,
    /// A named input of the run (`.input.<name>`).
    Input(ParamName),
    /// A field of the answer of an earlier step (`.step.<step>.<field>`), as the text of the step and the field.
    Step {
        /// The step read.
        step: String,
        /// The field of its answer.
        field: String,
    },
}

/// One `step` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRow {
    /// The id of the step (a kebab name, unique in the workflow).
    pub id: String,
    /// The task key (`call`, `do`, `switch`, `set` run; any other word is shown and never run).
    pub task: String,
    /// The module of the called word (a `call` step).
    pub module: Option<ModuleName>,
    /// The called word (a `call` step).
    pub word: Option<CommandWord>,
    /// What follows this step.
    pub flow: FlowRow,
}

/// The flow directive of a step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlowRow {
    /// The next step in order.
    Continue,
    /// The run ends here.
    End,
    /// Jump to the step with this id.
    Goto(String),
}

/// One `argument` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArgumentRow {
    /// The step the argument belongs to.
    pub step: String,
    /// The parameter name of the call.
    pub name: ParamName,
    /// Where the value comes from.
    pub source: SourceRow,
}

/// The whole workflow: the record and its part tables. A table the smallest runner does not use is still carried, so a workflow that
/// needs it is refused by name and never run as something smaller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanRows {
    /// The name of the workflow.
    pub name: WorkflowName,
    /// The program the workflow is bound to (`binding-for`), if any.
    pub program: Option<ProgramName>,
    /// The `step` rows.
    pub steps: Vec<StepRow>,
    /// The `argument` rows.
    pub arguments: Vec<ArgumentRow>,
    /// The number of `case`, `test` and `member` rows (none of them run in the smallest runner).
    pub branches: usize,
    /// The `unread` rows: the step and the name of a part the importer could not read.
    pub unread: Vec<(String, String)>,
}
