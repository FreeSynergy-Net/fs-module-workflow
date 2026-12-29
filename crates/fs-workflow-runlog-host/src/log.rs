//! Pattern: Adapter – the run log port onto the object host: the port, its clock and the stamp-expired refusal.

use fs_core_command::CommandAnswer;
use fs_core_door_client::Verified;
use fs_core_object_host::{ModuleKey, ObjectHost, StepRow};
use fs_core_value::{CheckedName as _, ObjectId};
use fs_workflow_runner::{LogRefused, RunHeader, RunLog, RunState, StepOutcome, StepRecord};
use tokio::runtime::Handle;

/// The stable code of a write the door no longer grants (the stamp expired or writes were stopped).
pub const STAMP_EXPIRED: &str = "stamp-expired";

/// The stable code of a start whose moment cannot be written as UTC text (outside the years 0 to 9999): the run is not begun.
pub const START_OUT_OF_RANGE: &str = "start-out-of-range";

/// The clock of the log: the moment in milliseconds the host takes, and the text form of the `ended` column.
pub trait Clock {
    /// `(milliseconds, ended text)` of this moment.
    fn now(&self) -> (i64, String);
}

/// The run log in the object host.
pub struct HostRunLog<'a, C> {
    host: &'a ObjectHost,
    key: &'a ModuleKey,
    kind: &'a str,
    verified: Verified,
    runtime: Handle,
    clock: C,
}

impl<'a, C: Clock> HostRunLog<'a, C> {
    /// A log of the kind `kind` (the kind of the run header), for the run started by `verified`.
    #[must_use]
    pub const fn new(
        host: &'a ObjectHost,
        key: &'a ModuleKey,
        kind: &'a str,
        verified: Verified,
        runtime: Handle,
        clock: C,
    ) -> Self {
        Self {
            host,
            key,
            kind,
            verified,
            runtime,
            clock,
        }
    }
}

/// The state word of the header for a state of the runner (`None`: the run stays `running`).
const fn state_word(state: RunState) -> Option<&'static str> {
    match state {
        RunState::Running => None,
        RunState::Done => Some("done"),
        RunState::Refused => Some("refused"),
    }
}

/// The derived name of a run: the workflow key, `@`, the start moment in UTC (the one text of `fs-core-time`, `YYYY-MM-DDTHH:MM:SS.mmmZ`). Never free text and never a caller
/// value. `None` when the start lies outside the years 0 to 9999: such a start is refused.
#[must_use]
pub fn run_name(header: &RunHeader, started_ms: i64) -> Option<String> {
    let started = fs_core_time::Utc::from_millis(started_ms).to_rfc3339()?;
    Some(format!("{}@{started}", header.workflow))
}

/// The columns a run's header row is made with: the name (derived from the workflow key and the start moment `started_ms` the host takes),
/// the workflow, the state, the digest of the plan it runs (lower-case hex) and, when the start came through a word, the module, the word
/// and the setting that chose the workflow, so the record shows why this workflow ran.
#[must_use]
pub fn header_columns(header: &RunHeader, started_ms: i64) -> Option<Vec<(String, String)>> {
    use std::fmt::Write as _;
    let mut digest = String::new();
    for byte in header.digest.as_bytes() {
        let _ = write!(digest, "{byte:02x}");
    }
    let mut given = vec![
        ("name".to_owned(), run_name(header, started_ms)?),
        ("workflow".to_owned(), header.workflow.to_string()),
        ("state".to_owned(), "running".to_owned()),
        ("digest".to_owned(), digest),
    ];
    if let Some(via) = &header.via {
        given.push(("module".to_owned(), via.module.to_string()));
        given.push(("word".to_owned(), via.word.to_string()));
        if let Some(setting) = &via.setting {
            given.push(("setting".to_owned(), setting.clone()));
        }
    }
    Some(given)
}

/// The name of the step row: its position, the module and the word, so it is unique in the run and a window reads which call it was
/// (`1-tasks-create`; the position first, the parts joined by dashes).
fn step_name(record: &StepRecord) -> String {
    format!(
        "{}-{}-{}",
        record.position,
        record.module.as_str(),
        record.word.as_str()
    )
}

/// The canonical reference text of the object a step's answer made or named, when it has one.
fn answer_text(record: &StepRecord) -> Option<String> {
    match &record.outcome {
        StepOutcome::Answered(CommandAnswer::Record(id) | CommandAnswer::Object(id)) => {
            Some(format!("urn:uuid:{id}"))
        }
        _ => None,
    }
}

impl<C: Clock> RunLog for HostRunLog<'_, C> {
    fn begin(&self, header: &RunHeader) -> Result<ObjectId, LogRefused> {
        let grant = self
            .verified
            .write()
            .map_err(|_| LogRefused(STAMP_EXPIRED))?;
        let (now, _) = self.clock.now();
        let given = header_columns(header, now).ok_or(LogRefused(START_OUT_OF_RANGE))?;
        self.runtime
            .block_on(
                self.host
                    .module_create(self.kind, self.key, &given, &grant, now),
            )
            .map(|created| created.id)
            .map_err(|_| LogRefused("log-refused"))
    }

    fn step_done(
        &self,
        run: &ObjectId,
        record: &StepRecord,
        state: RunState,
    ) -> Result<(), LogRefused> {
        let grant = self
            .verified
            .write()
            .map_err(|_| LogRefused(STAMP_EXPIRED))?;
        let (now, ended) = self.clock.now();
        let row = StepRow {
            step: step_name(record),
            answer: answer_text(record),
            outcome: None,
            ended,
        };
        self.runtime
            .block_on(self.host.run_step_done(
                self.kind,
                self.key,
                *run,
                &row,
                state_word(state),
                &grant,
                now,
            ))
            .map(|_| ())
            .map_err(|_| LogRefused("log-refused"))
    }
}
