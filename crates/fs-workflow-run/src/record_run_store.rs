//! Pattern: Adapter – [`RunStore`] over [`RunRecords`]: the run as a `workflow-runs` record and every step phase as an append-only
//! `run-step` record (CUT-run-step-kind; rows M1-M3 of pair 1).
//!
//! M1: a step record is named by run + position + phase; `position` numbers the step INSTANCE and is stamped by the host at the
//! `Started` write (1 + the highest, no gap); the `Finished` write carries the position of the open `Started` of its step and the host
//! refuses a second one. M2: whether a run exists and is ended is read from its STORED record on every call, never from this adapter's
//! memory (a waiting run is appended to after a restart). M3: two append-only records per step, never an update; `history` refuses a
//! `Finished` without its `Started`, a double `Finished` and a gap. Every secret check happens in the host's write, not here.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use crate::record_codec::{
    broken, check_pairs, origin_of, phase_of, read_back, state_in, state_word, text,
};
use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow::MetadataValue;

use crate::{
    Given, Op, RUN_KIND, RecordName, RunHistory, RunId, RunOrigin, RunRecords, RunState, RunStore,
    STEP_KIND, Stamp, StepRecord, Stored, StoredRecord, WorkflowDigest,
};

/// The run store over the host's records.
pub struct RecordRunStore<R> {
    pub(crate) records: R,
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

impl<R: RunRecords> RecordRunStore<R> {
    /// The stored run record (M2: from the store, every call).
    pub(crate) async fn run_record(&self, run: &RunId) -> Result<StoredRecord, Refusal> {
        let name = RecordName::of(run.as_str());
        match self.records.read(&name).await? {
            Some(record) if record.kind == RUN_KIND => Ok(record),
            _ => Err(Refusal::saying(&kinds::NOT_FOUND, "no such run")),
        }
    }

    pub(crate) async fn steps_of(&self, run: &RunId) -> Result<Vec<StoredRecord>, Refusal> {
        self.records
            .referring(STEP_KIND, "run", &RecordName::of(run.as_str()))
            .await
    }
}

impl<R: RunRecords> RunStore for RecordRunStore<R> {
    fn begin<'a>(&'a self, workflow: &'a WorkflowName, origin: RunOrigin) -> Stored<'a, RunId> {
        Box::pin(async move {
            let mut fields = vec![
                ("workflow", text(workflow.as_str())),
                ("digest", text(origin.digest().as_str())),
                ("profile", text(origin.profile().name())),
                ("state", text(state_word(RunState::Running))),
                ("initiator", Given::Stamped(Stamp::Initiator)),
                ("started", Given::Stamped(Stamp::Now)),
            ];
            if let Some(subject) = origin.subject() {
                fields.push(("subject", Given::Foreign(subject.clone())));
            }
            if let Some(consent) = origin.consent() {
                fields.push(("consent", Given::Foreign(consent.clone())));
            }
            if let Some(commit) = origin.commit() {
                fields.push(("commit", text(commit.as_str())));
            }
            let mut ops = vec![Op::Create(crate::NewRecord {
                kind: RUN_KIND,
                fields,
                names: &[],
                parts: Vec::new(),
            })];
            // one write: the run begins if and only if its consent is used up
            if let Some((consent, start)) = origin.consent_start(workflow) {
                ops.push(Op::UseUp { consent, start });
            }
            let made = self.records.write(ops).await?;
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

    fn mark_lost<'a>(&'a self, run: &'a RunId) -> Stored<'a, ()> {
        Box::pin(async move {
            let header = self.run_record(run).await?;
            let state = state_in(&header)?;
            if !state.may_be_lost() {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "only a running or waiting run is lost",
                ));
            }
            self.records
                .write(vec![Op::PutOwn {
                    record: header.name,
                    field: "state",
                    expect: MetadataValue::Text(state_word(state).to_owned()),
                    value: MetadataValue::Text(state_word(RunState::Lost).to_owned()),
                }])
                .await
                .map(|_| ())
        })
    }

    fn set_result<'a>(&'a self, run: &'a RunId, result: RecordName) -> Stored<'a, ()> {
        Box::pin(async move {
            let header = self.run_record(run).await?;
            if !state_in(&header)?.may_hold_result() || header.reference("result").is_some() {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "the result is written once, when the run is done or failed",
                ));
            }
            self.records
                .write(vec![Op::SetOnce {
                    record: header.name,
                    field: "result",
                    value: result,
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
            let origin = origin_of(&header, digest, profile)?;
            let stored = self.steps_of(run).await?;
            let phases = stored.iter().map(phase_of).collect::<Result<Vec<_>, _>>()?;
            check_pairs(&phases)?;
            let steps = phases
                .iter()
                .map(read_back)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Some(RunHistory {
                workflow,
                origin,
                state: state_in(&header)?,
                result: header.reference("result").cloned(),
                steps,
            }))
        })
    }
}
