//! Pattern: Adapter – [`RunStore`] over [`RunRecords`]: the run as a `workflow-runs` record and every step phase as an append-only
//! `run-step` record (CUT-run-step-kind; rows M1-M3 of pair 1).
//!
//! M1: a step record is named by run + position + phase; `position` numbers the step INSTANCE and is stamped by the host at the
//! `Started` write (1 + the highest, no gap); the `Finished` write carries the position of the open `Started` of its step and the host
//! refuses a second one. M2: whether a run exists and is ended is read from its STORED record on every call, never from this adapter's
//! memory (a waiting run is appended to after a restart). M3: two append-only records per step, never an update; `history` refuses a
//! `Finished` without its `Started`, a double `Finished` and a gap. Every secret check happens in the host's write, not here.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_decision::Answer;
use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow::{MetadataValue, StepId, StepKindWord};

use crate::{
    FieldName, Given, NewRecord, Op, RUN_KIND, RecordName, RunHistory, RunId, RunOrigin,
    RunRecords, RunState, RunStore, STEP_KIND, Stamp, StepEnd, StepRecord, StepResult, Stored,
    StoredRecord, WorkflowDigest,
};

/// The run store over the host's records.
pub struct RecordRunStore<R> {
    records: R,
}

impl<R: RunRecords> RecordRunStore<R> {
    /// A store over `records`.
    #[must_use]
    pub fn new(records: R) -> Self {
        Self { records }
    }

    /// The records (the fake of a test keeps its own view).
    #[must_use]
    pub fn records(&self) -> &R {
        &self.records
    }
}

fn text(value: &str) -> Given {
    Given::Value(MetadataValue::Text(value.to_owned()))
}

fn broken(detail: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, detail)
}

fn state_word(state: RunState) -> &'static str {
    match state {
        RunState::Running => "running",
        RunState::Waiting => "waiting",
        RunState::Done => "done",
        RunState::Refused => "refused",
    }
}

fn state_of(word: &str) -> Option<RunState> {
    [
        RunState::Running,
        RunState::Waiting,
        RunState::Done,
        RunState::Refused,
    ]
    .into_iter()
    .find(|s| state_word(*s) == word)
}

fn end_word(end: StepEnd) -> &'static str {
    match end {
        StepEnd::Continued => "continued",
        StepEnd::Waiting => "waiting",
        StepEnd::Refused => "refused",
    }
}

fn answer_word(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "yes",
        Answer::No => "no",
        Answer::Open => "open",
    }
}

impl<R: RunRecords> RecordRunStore<R> {
    /// The stored run record (M2: from the store, every call).
    async fn run_record(&self, run: &RunId) -> Result<StoredRecord, Refusal> {
        let name = RecordName::of(run.as_str());
        match self.records.read(&name).await? {
            Some(record) if record.kind == RUN_KIND => Ok(record),
            _ => Err(Refusal::saying(&kinds::NOT_FOUND, "no such run")),
        }
    }

    async fn steps_of(&self, run: &RunId) -> Result<Vec<StoredRecord>, Refusal> {
        self.records
            .referring(STEP_KIND, "run", &RecordName::of(run.as_str()))
            .await
    }
}

fn state_in(record: &StoredRecord) -> Result<RunState, Refusal> {
    record
        .text("state")
        .and_then(state_of)
        .ok_or_else(|| broken("bad-run-record"))
}

/// What one stored step record says, read once.
struct Phase<'a> {
    record: &'a StoredRecord,
    started: bool,
    position: i64,
}

fn phase_of(record: &StoredRecord) -> Result<Phase<'_>, Refusal> {
    let started = match record.text("phase") {
        Some("started") => true,
        Some("finished") => false,
        _ => return Err(broken("bad-step-phase")),
    };
    let position = record
        .whole("position")
        .filter(|p| *p >= 1)
        .ok_or_else(|| broken("bad-step-position"))?;
    Ok(Phase {
        record,
        started,
        position,
    })
}

fn step_and_key(record: &StoredRecord) -> Result<(StepId, StepKindWord), Refusal> {
    let step = record
        .text("step")
        .and_then(|t| StepId::parse(t).ok())
        .ok_or_else(|| broken("bad-step-name"))?;
    let key = record
        .text("key")
        .and_then(|t| StepKindWord::parse(t).ok())
        .ok_or_else(|| broken("bad-step-key"))?;
    Ok((step, key))
}

fn read_back(phase: &Phase<'_>) -> Result<StepRecord, Refusal> {
    let (step, key) = step_and_key(phase.record)?;
    if phase.started {
        return Ok(StepRecord::Started { step, key });
    }
    let end = match phase.record.text("end") {
        Some("continued") => StepEnd::Continued,
        Some("waiting") => StepEnd::Waiting,
        Some("refused") => StepEnd::Refused,
        _ => return Err(broken("bad-step-end")),
    };
    let answer = match phase.record.text("answer") {
        None => None,
        Some("yes") => Some(Answer::Yes),
        Some("no") => Some(Answer::No),
        Some("open") => Some(Answer::Open),
        Some(_) => return Err(broken("bad-step-answer")),
    };
    let mut result = StepResult::none();
    for (name, value) in &phase.record.parts {
        let field = FieldName::parse(name).ok_or_else(|| broken("bad-result-name"))?;
        result = result
            .with(field, value.clone())
            .ok_or_else(|| broken("double-result-field"))?;
    }
    Ok(StepRecord::Finished {
        step,
        key,
        end,
        answer,
        result,
    })
}

impl<R: RunRecords> RunStore for RecordRunStore<R> {
    fn begin<'a>(&'a self, workflow: &'a WorkflowName, origin: RunOrigin) -> Stored<'a, RunId> {
        Box::pin(async move {
            let made = self
                .records
                .write(vec![Op::Create(crate::NewRecord {
                    kind: RUN_KIND,
                    fields: vec![
                        ("workflow", text(workflow.as_str())),
                        ("digest", text(origin.digest().as_str())),
                        ("profile", text(origin.profile().name())),
                        ("state", text(state_word(RunState::Running))),
                        ("initiator", Given::Stamped(Stamp::Initiator)),
                        ("started", Given::Stamped(Stamp::Now)),
                    ],
                    names: &[],
                    parts: Vec::new(),
                })])
                .await?;
            made.first()
                .map(|name| RunId::of(name.as_str()))
                .ok_or_else(|| broken("no-run-made"))
        })
    }

    fn append<'a>(&'a self, run: &'a RunId, record: StepRecord) -> Stored<'a, ()> {
        Box::pin(async move {
            let header = self.run_record(run).await?;
            if state_in(&header)?.ended() {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "the run is ended"));
            }
            let new = self.step_record(run, &record).await?;
            self.records.write(vec![Op::Create(new)]).await.map(|_| ())
        })
    }

    fn finish<'a>(&'a self, run: &'a RunId, record: StepRecord, to: RunState) -> Stored<'a, ()> {
        Box::pin(async move {
            let header = self.run_record(run).await?;
            let state = state_in(&header)?;
            if state.ended() {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "the run is ended"));
            }
            if record.is_started() || !state.may_become(to) {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "a run only moves forward",
                ));
            }
            let new = self.step_record(run, &record).await?;
            // ONE write: the finished record and the state of the run, both or neither
            self.records
                .write(vec![
                    Op::Create(new),
                    Op::PutOwn {
                        record: header.name,
                        field: "state",
                        expect: MetadataValue::Text(state_word(state).to_owned()),
                        value: MetadataValue::Text(state_word(to).to_owned()),
                    },
                ])
                .await
                .map(|_| ())
        })
    }

    fn move_to<'a>(&'a self, run: &'a RunId, to: RunState) -> Stored<'a, ()> {
        Box::pin(async move {
            let header = self.run_record(run).await?;
            let state = state_in(&header)?;
            if !state.may_become(to) {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "a run only moves forward",
                ));
            }
            self.records
                .write(vec![Op::PutOwn {
                    record: header.name,
                    field: "state",
                    expect: MetadataValue::Text(state_word(state).to_owned()),
                    value: MetadataValue::Text(state_word(to).to_owned()),
                }])
                .await
                .map(|_| ())
        })
    }

    fn history<'a>(&'a self, run: &'a RunId) -> Stored<'a, Option<RunHistory>> {
        Box::pin(async move {
            let header = match self.run_record(run).await {
                Ok(header) => header,
                Err(refusal) if refusal.detail() == "no such run" => return Ok(None),
                Err(refusal) => return Err(refusal),
            };
            let workflow = header
                .text("workflow")
                .and_then(|t| WorkflowName::parse(t).ok())
                .ok_or_else(|| broken("bad-run-record"))?;
            let digest = header
                .text("digest")
                .and_then(WorkflowDigest::parse)
                .ok_or_else(|| broken("bad-run-record"))?;
            let profile = header
                .text("profile")
                .and_then(|t| ProfileRef::named(t).ok())
                .ok_or_else(|| broken("bad-run-record"))?;
            let stored = self.steps_of(run).await?;
            let phases = stored.iter().map(phase_of).collect::<Result<Vec<_>, _>>()?;
            check_pairs(&phases)?;
            let steps = phases
                .iter()
                .map(read_back)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Some(RunHistory {
                workflow,
                origin: RunOrigin::new(digest, profile),
                state: state_in(&header)?,
                steps,
            }))
        })
    }
}

impl<R: RunRecords> RecordRunStore<R> {
    /// The record of one step phase to create (the position of a finished is read from the stored open started).
    async fn step_record(&self, run: &RunId, record: &StepRecord) -> Result<NewRecord, Refusal> {
        let reference = RecordName::of(run.as_str());
        let new = match record {
            StepRecord::Started { step, key } => crate::NewRecord {
                kind: STEP_KIND,
                fields: vec![
                    ("run", Given::Reference(reference)),
                    ("phase", text("started")),
                    ("step", text(step.as_str())),
                    ("key", text(key.as_str())),
                    (
                        "position",
                        Given::Stamped(Stamp::Sequence { within: "run" }),
                    ),
                    ("at", Given::Stamped(Stamp::Now)),
                ],
                names: &["run", "position", "phase"],
                parts: Vec::new(),
            },
            StepRecord::Finished {
                step,
                key,
                end,
                answer,
                result,
            } => {
                let position = self.open_position(run, step).await?;
                let mut fields = vec![
                    ("run", Given::Reference(reference)),
                    ("phase", text("finished")),
                    ("step", text(step.as_str())),
                    ("key", text(key.as_str())),
                    ("position", Given::Value(MetadataValue::Whole(position))),
                    ("end", text(end_word(*end))),
                    ("at", Given::Stamped(Stamp::Now)),
                ];
                if let Some(answer) = answer {
                    fields.push(("answer", text(answer_word(*answer))));
                }
                crate::NewRecord {
                    kind: STEP_KIND,
                    fields,
                    names: &["run", "position", "phase"],
                    parts: result
                        .entries()
                        .map(|(n, v)| (n.as_str().to_owned(), v.clone()))
                        .collect(),
                }
            }
        };
        Ok(new)
    }
}

impl<R: RunRecords> RecordRunStore<R> {
    /// The position of the open `Started` of `step` (one with no `Finished` yet); none = refused (M1: a finished for an unknown or a
    /// closed position).
    async fn open_position(&self, run: &RunId, step: &StepId) -> Result<i64, Refusal> {
        let stored = self.steps_of(run).await?;
        let phases = stored.iter().map(phase_of).collect::<Result<Vec<_>, _>>()?;
        phases
            .iter()
            .filter(|p| p.started && p.record.text("step") == Some(step.as_str()))
            .map(|p| p.position)
            .filter(|position| !phases.iter().any(|f| !f.started && f.position == *position))
            .max()
            .ok_or_else(|| Refusal::saying(&kinds::FORBIDDEN, "no open step to finish"))
    }
}

/// M3: started positions are 1..n without a gap or a duplicate; every finished has its started (same step) and none has two.
fn check_pairs(phases: &[Phase<'_>]) -> Result<(), Refusal> {
    let mut started: Vec<i64> = phases
        .iter()
        .filter(|p| p.started)
        .map(|p| p.position)
        .collect();
    started.sort_unstable();
    if started
        .iter()
        .zip(1_i64..)
        .any(|(position, expected)| *position != expected)
    {
        return Err(broken("gap-or-duplicate-position"));
    }
    let mut seen = Vec::new();
    for finished in phases.iter().filter(|p| !p.started) {
        let Some(begin) = phases
            .iter()
            .find(|p| p.started && p.position == finished.position)
        else {
            return Err(broken("finished-without-started"));
        };
        if begin.record.text("step") != finished.record.text("step") {
            return Err(broken("finished-of-another-step"));
        }
        if seen.contains(&finished.position) {
            return Err(broken("double-finished"));
        }
        seen.push(finished.position);
    }
    Ok(())
}
