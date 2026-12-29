//! Pattern: Adapter (second half) – the step records [`RecordRunStore`] writes: the `Started` and `Finished` record of one step phase and
//! the lookup of the open position a `Finished` needs. Split from `record_run_store.rs` (300-line rule); same rules (M1, M3).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use crate::record_codec::{answer_word, end_word, phase_of, text};
use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_types::CheckedName as _;
use fs_workflow::{MetadataValue, StepId};

use crate::{
    Given, NewRecord, RecordName, RecordRunStore, RunId, RunRecords, STEP_KIND, Stamp, StepRecord,
};

impl<R: RunRecords> RecordRunStore<R> {
    /// The record of one step phase to create (the position of a finished is read from the stored open started).
    pub(crate) async fn step_record(
        &self,
        run: &RunId,
        record: &StepRecord,
    ) -> Result<NewRecord, Refusal> {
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
    pub(crate) async fn open_position(&self, run: &RunId, step: &StepId) -> Result<i64, Refusal> {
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
