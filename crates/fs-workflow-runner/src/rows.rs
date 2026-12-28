//! Pattern: Value Object – the rows of a workflow as the object host serves them: the record and its part tables, already typed at the edge.
//!
//! The host's items are plain columns; the adapter that reads them turns each column into the type named here (a reference text into a
//! typed source, a kebab text into a name). The text of the `ref` column is read in [`crate::source_from_columns`], the one edge: a row that arrives here holds typed values only.
//! The order of every `Vec` is the order key of the rows, in the order the host served them.

use fs_core_command::{ParamName, WorkflowName};
use fs_core_value::{CommandWord, ContextRef, ModuleName, ProgramName, Reference};

/// Where an argument gets its value (the typed form of the `literal` and `ref` columns of an `argument` row).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceRow {
    /// A text written in the workflow.
    Literal(String),
    /// A pointer into the context of the run: the subject, a named input or a field of the answer of an earlier step.
    Context(ContextRef),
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
    /// The operator a decision step calls (the `operator` column), if declared.
    pub operator: Option<String>,
    /// The machine seat declared to serve that operator (the `seat` column, read by [`crate::seat_from_column`]), if declared.
    pub seat: Option<Reference>,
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

/// The four kinds of an outcome, the words a switch over an operator answer names (the kinds of `Outcome` of `fs-core-value`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutcomeKind {
    /// `yes`.
    Yes,
    /// `no`.
    No,
    /// `nothing`: the decision has no say.
    Nothing,
    /// `not-yet`: the decision waits.
    NotYet,
}

impl OutcomeKind {
    /// Every kind.
    pub const ALL: [Self; 4] = [Self::Yes, Self::No, Self::Nothing, Self::NotYet];

    /// The kind a word names; `None` for any other text (`open` is no word any more).
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "yes" => Some(Self::Yes),
            "no" => Some(Self::No),
            "nothing" => Some(Self::Nothing),
            "not-yet" => Some(Self::NotYet),
            _ => None,
        }
    }
}

/// One `case` row: an arm of a switch step. A case with no `test` row is the `otherwise` case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseRow {
    /// The switch step.
    pub step: String,
    /// The key of the case (unique in the workflow).
    pub key: String,
    /// Where the arm leads.
    pub flow: FlowRow,
}

/// What a `test` row asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestKind {
    /// The answer of the step `of` is of this kind.
    Answer(OutcomeKind),
    /// A comparison of a field of the answer (not a decision test).
    Field,
}

/// One `test` row of a case (several rows of one case are joined by AND).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestRow {
    /// The case it belongs to.
    pub case_key: String,
    /// The step whose answer is tested.
    pub of: String,
    /// What is asked.
    pub kind: TestKind,
}

/// The whole workflow: the record and its part tables. A table the smallest runner does not use is still carried, so a workflow that
/// needs it is refused by name and never run as something smaller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanRows {
    /// The name of the workflow.
    pub name: WorkflowName,
    /// The program the workflow is bound to (`binding-for`), if any.
    pub program: Option<ProgramName>,
    /// The kind of the workflow (`binding-kind`), if any; plain text like the plan binding.
    pub kind: Option<String>,
    /// The command word it is bound to (`binding-word`), if any.
    pub word: Option<String>,
    /// The variant (`binding-variant`), if any.
    pub variant: Option<String>,
    /// The `step` rows.
    pub steps: Vec<StepRow>,
    /// The `argument` rows.
    pub arguments: Vec<ArgumentRow>,
    /// The `case` rows (a switch's arms; none of them run in the smallest runner, the plan check reads them).
    pub cases: Vec<CaseRow>,
    /// The `test` rows of the cases.
    pub tests: Vec<TestRow>,
    /// The number of `member` rows (a `do` does not run in the smallest runner).
    pub members: usize,
    /// The `unread` rows: the step and the name of a part the importer could not read.
    pub unread: Vec<(String, String)>,
}
