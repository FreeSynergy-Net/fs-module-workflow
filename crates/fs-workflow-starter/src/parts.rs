//! Pattern: Adapter (the edge) – the flat part tables of a workflow object, as the host serves them, become the typed [`PlanRows`].
//!
//! The host's items are plain columns of text: the record and one table per part (`step`, `argument`, `case`, `test`, `member`,
//! `unread`), the rows in the order key of the host. This is the ONE place where those texts become types: a name, a reference
//! (`source_from_columns`), a seat (`seat_from_column`), an outcome kind. A column that does not read is a refusal with a stable code,
//! never a default. The host adapter only has to fill [`PartTables`]; it needs no type of this module.

use fs_core_command::{ParamName, WorkflowName};
use fs_core_value::{CheckedName as _, CommandWord, ModuleName, ProgramName};
use fs_workflow_runner::{
    ArgumentRow, CaseRow, FlowRow, OutcomeKind, PlanRows, StepRow, TestKind, TestRow,
    seat_from_column, source_from_columns,
};

use crate::RowsUnreadable;

/// One row of a part table: `(column, text)` pairs; a column that is not set is absent.
pub type PartRow = Vec<(String, String)>;

/// The record and its part tables of one workflow object.
#[derive(Clone, Debug, Default)]
pub struct PartTables {
    /// The name of the workflow (the key of the record).
    pub name: String,
    /// The program the workflow is bound to (`binding-for`), if any.
    pub program: Option<String>,
    /// The kind of the workflow (`binding-kind`), if any.
    pub kind: Option<String>,
    /// The command word it is bound to (`binding-word`), if any.
    pub word: Option<String>,
    /// The variant (`binding-variant`), if any.
    pub variant: Option<String>,
    /// The `step` rows.
    pub step: Vec<PartRow>,
    /// The `argument` rows.
    pub argument: Vec<PartRow>,
    /// The `case` rows.
    pub case: Vec<PartRow>,
    /// The `test` rows.
    pub test: Vec<PartRow>,
    /// The `member` rows (only counted).
    pub member: Vec<PartRow>,
    /// The `unread` rows.
    pub unread: Vec<PartRow>,
}

fn col<'a>(row: &'a PartRow, name: &str) -> Option<&'a str> {
    row.iter()
        .find(|(column, _)| column == name)
        .map(|(_, text)| text.as_str())
}

fn need<'a>(row: &'a PartRow, name: &str) -> Result<&'a str, RowsUnreadable> {
    col(row, name).ok_or(RowsUnreadable("parts-column-missing"))
}

fn bad<T, E>(made: Result<T, E>, code: &'static str) -> Result<T, RowsUnreadable> {
    made.map_err(|_| RowsUnreadable(code))
}

fn flow(row: &PartRow, target_column: &str) -> Result<FlowRow, RowsUnreadable> {
    match need(row, "flow")? {
        "continue" => Ok(FlowRow::Continue),
        "end" => Ok(FlowRow::End),
        "goto" => Ok(FlowRow::Goto(need(row, target_column)?.to_owned())),
        _ => Err(RowsUnreadable("parts-flow-unreadable")),
    }
}

/// The typed rows of `tables`.
///
/// # Errors
/// [`RowsUnreadable`] for the first column that is missing or does not read.
pub fn rows_from_parts(tables: &PartTables) -> Result<PlanRows, RowsUnreadable> {
    let mut steps = Vec::with_capacity(tables.step.len());
    for row in &tables.step {
        steps.push(StepRow {
            id: need(row, "step-id")?.to_owned(),
            task: need(row, "task")?.to_owned(),
            module: col(row, "module")
                .map(|text| bad(ModuleName::parse(text), "parts-module-unreadable"))
                .transpose()?,
            word: col(row, "word")
                .map(|text| bad(CommandWord::parse(text), "parts-word-unreadable"))
                .transpose()?,
            flow: flow(row, "flow-target")?,
            operator: col(row, "operator").map(str::to_owned),
            seat: col(row, "seat")
                .map(|text| bad(seat_from_column(text), "parts-seat-unreadable"))
                .transpose()?,
        });
    }
    let mut arguments = Vec::with_capacity(tables.argument.len());
    for row in &tables.argument {
        let (literal, reference) = match need(row, "kind")? {
            "literal" => (col(row, "literal"), None),
            "ref" => (None, col(row, "ref")),
            _ => return Err(RowsUnreadable("parts-kind-unreadable")),
        };
        arguments.push(ArgumentRow {
            step: need(row, "step-id")?.to_owned(),
            name: bad(
                ParamName::parse(need(row, "name")?),
                "parts-name-unreadable",
            )?,
            source: bad(
                source_from_columns(literal, reference),
                "parts-source-unreadable",
            )?,
        });
    }
    let mut cases = Vec::with_capacity(tables.case.len());
    for row in &tables.case {
        cases.push(CaseRow {
            step: need(row, "step-id")?.to_owned(),
            key: need(row, "case-key")?.to_owned(),
            flow: flow(row, "target-step-id")?,
        });
    }
    let mut tests = Vec::with_capacity(tables.test.len());
    for row in &tables.test {
        let kind = match need(row, "kind")? {
            "answer" => TestKind::Answer(
                OutcomeKind::parse(need(row, "answer-on")?)
                    .ok_or(RowsUnreadable("parts-answer-unreadable"))?,
            ),
            "field" => TestKind::Field,
            _ => return Err(RowsUnreadable("parts-kind-unreadable")),
        };
        tests.push(TestRow {
            case_key: need(row, "case-key")?.to_owned(),
            of: need(row, "of")?.to_owned(),
            kind,
        });
    }
    let mut unread = Vec::with_capacity(tables.unread.len());
    for row in &tables.unread {
        unread.push((
            need(row, "step-id")?.to_owned(),
            need(row, "part")?.to_owned(),
        ));
    }
    Ok(PlanRows {
        name: bad(
            WorkflowName::parse(&tables.name),
            "parts-workflow-unreadable",
        )?,
        program: tables
            .program
            .as_deref()
            .map(|text| bad(ProgramName::parse(text), "parts-program-unreadable"))
            .transpose()?,
        kind: tables.kind.clone(),
        word: tables.word.clone(),
        variant: tables.variant.clone(),
        steps,
        arguments,
        cases,
        tests,
        members: tables.member.len(),
        unread,
    })
}
