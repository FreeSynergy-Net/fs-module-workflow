//! Pattern: Adapter – the `RunLog` port of the runner onto the object host (one place, no workflow-specific code).
//!
//! The header of a run is made by `module_create` (the state `running`, the workflow name) and every step by `run_step_done`: ONE unit
//! per step, written once, forward only, as the PERSON who started the run (the host checks the person-origin chain and the module key).
//! The adapter keeps the verified call of the starting call for the whole run and asks it for a fresh write grant at every write; a run
//! that outlives the stamp is refused with `stamp-expired` (the door stops or ages the stamp; a stamp lives at most 15 minutes): a long run is limited until the door has a renewable parent stamp, and it ends with that reason, never silently.
//!
//! The runner is synchronous and the host is asynchronous: the adapter drives each word on the runtime handle it was given, so it must be
//! used from a thread that is NOT a runtime worker (a blocking task).

use fs_core_command::CommandAnswer;
use fs_core_door_client::Verified;
use fs_core_object_host::{ModuleKey, ObjectHost, StepRow};
use fs_core_value::{CheckedName as _, ObjectId};
use fs_workflow_runner::{LogRefused, RunHeader, RunLog, RunState, StepOutcome, StepRecord};
use tokio::runtime::Handle;

/// The stable code of a write the door no longer grants (the stamp expired or writes were stopped).
pub const STAMP_EXPIRED: &str = "stamp-expired";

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
        let given = vec![
            ("workflow".to_owned(), header.workflow.to_string()),
            ("state".to_owned(), "running".to_owned()),
        ];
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
                run.clone(),
                &row,
                state_word(state),
                &grant,
                now,
            ))
            .map(|_| ())
            .map_err(|_| LogRefused("log-refused"))
    }
}
