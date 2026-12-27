//! Pattern: Read Model – the runs as rows a window draws (the "Runs" window of the demo: one row per run, its steps below it).
//!
//! Read only: a row is made from what the runner wrote (the header, the state, the step records) and nothing else; it holds typed values
//! and stable codes, never a sentence (the window turns a code into its text object). A secret output is never shown: the row of a step
//! whose answer was a secret says [`StepResult::SecretWithheld`], and an output shows its kind and never its value.

use fs_core_command::CommandAnswer;
use fs_core_value::ObjectId;
use fs_workflow_runner::{RunHeader, RunState, StepOutcome, StepRecord};

/// One run, as the host holds it: its id, its header, where it is and its step records in order.
#[derive(Clone, Debug)]
pub struct RunData {
    /// The run, as an object.
    pub run: ObjectId,
    /// The header the run began with.
    pub header: RunHeader,
    /// Where the run is.
    pub state: RunState,
    /// The step records, in the order of the steps.
    pub steps: Vec<StepRecord>,
}

/// What a step came to, as a code or an id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepResult {
    /// The module answered with the id of a record it made or read.
    Record(ObjectId),
    /// The module answered with the id of an object it made or read.
    Object(ObjectId),
    /// The module answered with an output value of this kind (the kind word; the value is not shown).
    Output(String),
    /// The module refused, with its code.
    Refused(String),
    /// The call got no answer, with the stable code.
    NotSent(String),
    /// A reference could not be resolved, with the stable code and the place.
    Unresolved {
        /// `unresolved-reference` or `secret-in-reference`.
        code: String,
        /// The 1-based position of the step whose answer was read.
        from: u32,
        /// The field asked for.
        field: String,
    },
    /// The answer was a secret and is not kept.
    SecretWithheld,
}

/// One step of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepLine {
    /// 1-based position.
    pub position: u32,
    /// The module called.
    pub module: String,
    /// The word called.
    pub word: String,
    /// What came of it.
    pub result: StepResult,
}

/// One row of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRow {
    /// The run (what a selection hands back).
    pub run: ObjectId,
    /// The workflow that ran.
    pub workflow: String,
    /// Who started it: the canonical text of the reference of the person.
    pub started_by: String,
    /// Where the run is: `Running`, `Done` or `Refused` (the window says "failed" for a refused one).
    pub state: RunState,
    /// The steps, in order.
    pub steps: Vec<StepLine>,
}

fn result_of(outcome: &StepOutcome) -> StepResult {
    match outcome {
        StepOutcome::Answered(CommandAnswer::Record(id)) => StepResult::Record(*id),
        StepOutcome::Answered(CommandAnswer::Object(id)) => StepResult::Object(*id),
        StepOutcome::Answered(CommandAnswer::Output(value)) => {
            StepResult::Output(value.kind().word().to_owned())
        }
        StepOutcome::Answered(CommandAnswer::Refused(refusal)) => {
            StepResult::Refused(refusal.code.as_text())
        }
        StepOutcome::Answered(_) => StepResult::Refused("answer-unknown".to_owned()),
        StepOutcome::NotSent(code) => StepResult::NotSent((*code).to_owned()),
        StepOutcome::Unresolved { code, from, field } => StepResult::Unresolved {
            code: (*code).to_owned(),
            from: *from,
            field: field.clone(),
        },
        StepOutcome::SecretWithheld => StepResult::SecretWithheld,
    }
}

/// The rows of the window for `runs`, in the order given (the host lists newest first).
#[must_use]
pub fn run_rows(runs: &[RunData]) -> Vec<RunRow> {
    runs.iter()
        .map(|data| RunRow {
            run: data.run,
            workflow: data.header.workflow.to_string(),
            started_by: data.header.initiator.canonical(),
            state: data.state,
            steps: data
                .steps
                .iter()
                .map(|record| StepLine {
                    position: record.position,
                    module: record.module.to_string(),
                    word: record.word.to_string(),
                    result: result_of(&record.outcome),
                })
                .collect(),
        })
        .collect()
}
