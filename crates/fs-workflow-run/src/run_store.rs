//! Pattern: Port (write side of a Repository, append-only) – where the history of a run lives: ONE record per step phase, written
//! by the runner under the run's own seat, read back to resume (CUT-run-history, rows A2 + A4: H1-H11).
//!
//! The port knows no host: the real adapter over the object host comes with the host's record writes. What the port keeps is the
//! shape: append-only steps, a state that only moves forward, a `Started` record BEFORE a step does anything and a `Finished` record
//! after (so a crash between them is visible, H9), and results that are the typed [`StepResult`] the budgets already allowed (R3).

use fs_kernel_decision::Answer;
use fs_types::WorkflowName;
use fs_workflow::{StepId, StepKindWord};

use crate::{StepResult, Stored};

/// The place of a run in its life. It only moves forward: `Running -> Waiting -> Running`, and any of the two to an end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    /// A step is being done.
    Running,
    /// The run waits for an answer (a person, an operator).
    Waiting,
    /// Every step ran.
    Done,
    /// A step was refused.
    Refused,
}

impl RunState {
    /// Whether a run in this state may be moved to `to`: an ended run never moves again.
    #[must_use]
    pub fn may_become(self, to: Self) -> bool {
        matches!(
            (self, to),
            (Self::Running, Self::Waiting | Self::Done | Self::Refused)
                | (Self::Waiting, Self::Running | Self::Done | Self::Refused)
        )
    }

    /// Whether the run is over.
    #[must_use]
    pub fn ended(self) -> bool {
        matches!(self, Self::Done | Self::Refused)
    }
}

/// How a step ended (only a `Finished` record has it). A resume reads it: `Continued` is done and skipped, `Waiting` runs again after the
/// answer (nothing was done), `Refused` ended the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepEnd {
    /// The step did its work and the run went on.
    Continued,
    /// The step waits for an answer: NOTHING was done.
    Waiting,
    /// The step was refused.
    Refused,
}

/// One appended record of a step. The phase carries its own data: a `Started` record has no answer and no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepRecord {
    /// Written BEFORE the step does anything; no `Finished` after it means the step may have acted (never sent again blindly, H9).
    Started {
        /// The step.
        step: StepId,
        /// Its task key.
        key: StepKindWord,
    },
    /// Written after the step ended.
    Finished {
        /// The step.
        step: StepId,
        /// Its task key.
        key: StepKindWord,
        /// How it ended.
        end: StepEnd,
        /// What it answered (a step that never asked has none).
        answer: Option<Answer>,
        /// What THIS pass reported (empty when it reported nothing: an earlier pass of a loop is never recorded as this one).
        result: StepResult,
    },
}

impl StepRecord {
    /// The step this record is about.
    #[must_use]
    pub fn step(&self) -> &StepId {
        match self {
            Self::Started { step, .. } | Self::Finished { step, .. } => step,
        }
    }

    /// Whether this is the `Started` side.
    #[must_use]
    pub fn is_started(&self) -> bool {
        matches!(self, Self::Started { .. })
    }
}

/// What a run was started FROM: the workflow as it was (a version or digest the host computes) and the NAME of the permit profile.
/// The store keeps both so a resume can refuse a changed workflow (H8) and re-read the profile as it is now (H11); the runner never
/// invents them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunOrigin {
    /// The version or digest of the workflow at the start.
    pub workflow_digest: String,
    /// The name of the profile the run was started under.
    pub profile: String,
}

/// The name of a stored run, made by the store.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RunId(String);

impl RunId {
    /// A run id from the store's own text.
    #[must_use]
    pub fn of(text: &str) -> Self {
        Self(text.to_owned())
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a stored run holds: read back to resume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunHistory {
    /// The workflow that runs.
    pub workflow: WorkflowName,
    /// What it was started from.
    pub origin: RunOrigin,
    /// Where the run is.
    pub state: RunState,
    /// Every record, in the order they were appended.
    pub steps: Vec<StepRecord>,
}

/// Pattern: Port – the history of runs. Append-only: there is no word that changes or removes a record.
pub trait RunStore {
    /// A new run of `workflow` started from `origin`, state `Running`, no records.
    fn begin<'a>(&'a self, workflow: &'a WorkflowName, origin: RunOrigin) -> Stored<'a, RunId>;

    /// Appends one record. Refused when the run is ended (its history never grows).
    fn append<'a>(&'a self, run: &'a RunId, record: StepRecord) -> Stored<'a, ()>;

    /// Moves the run to `to`; refused when [`RunState::may_become`] says no.
    fn move_to<'a>(&'a self, run: &'a RunId, to: RunState) -> Stored<'a, ()>;

    /// The run and its records.
    fn history<'a>(&'a self, run: &'a RunId) -> Stored<'a, Option<RunHistory>>;
}
