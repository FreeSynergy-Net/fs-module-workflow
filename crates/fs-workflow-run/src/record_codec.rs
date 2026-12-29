//! Pattern: Value Object helpers of [`RecordRunStore`](crate::RecordRunStore): the words of a run record, the read-back of one stored step
//! phase and the pair check of M3. Split from `record_run_store.rs` (300-line rule); nothing here reads or writes a store.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_decision::Answer;
use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_types::CheckedName as _;
use fs_workflow::{MetadataValue, StepId, StepKindWord};

use crate::{
    CommitId, Given, RunOrigin, RunState, StepEnd, StepRecord, StepResult, StoredRecord,
    WorkflowDigest,
};
use fs_kernel_interfaces::object::ProfileRef;
use fs_workflow::FieldName;

pub(crate) fn text(value: &str) -> Given {
    Given::Value(MetadataValue::Text(value.to_owned()))
}

pub(crate) fn broken(detail: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, detail)
}

pub(crate) fn state_word(state: RunState) -> &'static str {
    match state {
        RunState::Running => "running",
        RunState::Waiting => "waiting",
        RunState::Done => "done",
        RunState::Failed => "failed",
        RunState::Refused => "refused",
        RunState::Lost => "lost",
    }
}

pub(crate) fn state_of(word: &str) -> Option<RunState> {
    [
        RunState::Running,
        RunState::Waiting,
        RunState::Done,
        RunState::Failed,
        RunState::Refused,
        RunState::Lost,
    ]
    .into_iter()
    .find(|s| state_word(*s) == word)
}

pub(crate) fn end_word(end: StepEnd) -> &'static str {
    match end {
        StepEnd::Continued => "continued",
        StepEnd::Waiting => "waiting",
        StepEnd::Refused => "refused",
    }
}

pub(crate) fn answer_word(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "yes",
        Answer::No => "no",
        Answer::Open => "open",
    }
}

pub(crate) fn state_in(record: &StoredRecord) -> Result<RunState, Refusal> {
    record
        .text("state")
        .and_then(state_of)
        .ok_or_else(|| broken("bad-run-record"))
}

/// What one stored step record says, read once.
pub(crate) struct Phase<'a> {
    pub(crate) record: &'a StoredRecord,
    pub(crate) started: bool,
    pub(crate) position: i64,
}

pub(crate) fn phase_of(record: &StoredRecord) -> Result<Phase<'_>, Refusal> {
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

pub(crate) fn step_and_key(record: &StoredRecord) -> Result<(StepId, StepKindWord), Refusal> {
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

pub(crate) fn read_back(phase: &Phase<'_>) -> Result<StepRecord, Refusal> {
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

/// M3: started positions are 1..n without a gap or a duplicate; every finished has its started (same step) and none has two.
pub(crate) fn check_pairs(phases: &[Phase<'_>]) -> Result<(), Refusal> {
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

/// The origin a stored run header says: the digest and profile already read, plus the subject, consent and commit when the header has
/// them. A commit that is not 40 lower-case hex characters is a broken record, never silently dropped.
pub(crate) fn origin_of(
    header: &StoredRecord,
    digest: WorkflowDigest,
    profile: ProfileRef,
) -> Result<RunOrigin, Refusal> {
    let mut origin = RunOrigin::new(digest, profile);
    if let Some(subject) = header.reference("subject") {
        origin = origin.about(subject.clone());
    }
    if let Some(consent) = header.reference("consent") {
        origin = origin.consented(consent.clone());
    }
    if let Some(text) = header.text("commit") {
        let commit = CommitId::parse(text).ok_or_else(|| broken("bad-run-record"))?;
        origin = origin.at_commit(commit);
    }
    Ok(origin)
}
