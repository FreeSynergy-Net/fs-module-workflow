//! Pattern: Memento + Value Object – what the steps of a run reported, by step, typed (text, whole, flag).
//!
//! A target turns its output into typed values ONCE, at its edge ([`StepResult`]); the run keeps them for the later `with` and `switch` of
//! the SAME run and nowhere else (M-a: never in a log, a report or an export; a reference `$context.<step>.<field>` is the only way to
//! name one). The value type is [`MetadataValue`] of `fs-workflow` (no third value type). Limits are budget counters, never a constant:
//! over a limit the step is refused, never truncated (M-d).

use std::collections::BTreeMap;

use fs_workflow::{MetadataValue, StepId};

use fs_workflow::FieldName;

/// The field name that is reserved for the decision of a step: a target cannot report it.
pub const RESERVED_ANSWER: &str = "answer";
/// The budget counter: how many fields one step may report (a counter that is not listed allows none).
pub const RESULT_FIELDS: &str = "result-fields";
/// The budget counter: the longest text of one reported field, in bytes.
pub const RESULT_FIELD_BYTES: &str = "result-field-bytes";
/// The budget counter: all reported bytes of one run.
pub const RESULT_RUN_BYTES: &str = "result-run-bytes";

/// Pattern: Value Object – the typed fields one step reported.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct StepResult(Vec<(FieldName, MetadataValue)>);

impl StepResult {
    /// No fields.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// With one more field; `None` when the step reported that name already (a second value never replaces the first, never guessed).
    #[must_use]
    pub fn with(mut self, name: FieldName, value: MetadataValue) -> Option<Self> {
        // the word `answer` is the decision of a step, never a reported field (a `switch` reads it as the answer, A2 M3)
        if name.as_str() == RESERVED_ANSWER || self.0.iter().any(|(n, _)| *n == name) {
            return None;
        }
        self.0.push((name, value));
        Some(self)
    }

    /// The value of `name`.
    #[must_use]
    pub fn get(&self, name: &FieldName) -> Option<&MetadataValue> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// The fields, in the order they were reported.
    pub fn entries(&self) -> impl Iterator<Item = (&FieldName, &MetadataValue)> {
        self.0.iter().map(|(n, v)| (n, v))
    }

    /// How many fields.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the step reported nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The bytes the fields hold (the text of a text; a whole and a flag count 8 and 1).
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.0.iter().map(|(_, v)| field_bytes(v)).sum()
    }

    /// The most bytes one field holds.
    #[must_use]
    pub fn widest(&self) -> u64 {
        self.0
            .iter()
            .map(|(_, v)| field_bytes(v))
            .max()
            .unwrap_or(0)
    }
}

fn field_bytes(value: &MetadataValue) -> u64 {
    match value {
        MetadataValue::Text(text) => u64::try_from(text.len()).unwrap_or(u64::MAX),
        MetadataValue::Whole(_) => 8,
        _ => 1,
    }
}

/// `Debug` shows the names, never the values (M-a).
impl std::fmt::Debug for StepResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.0.iter().map(|(n, _)| n.as_str()).collect();
        write!(f, "StepResult({names:?})")
    }
}

/// Pattern: Memento – the results of the steps that ran, by step id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Results {
    by_step: BTreeMap<StepId, StepResult>,
    bytes: u64,
}

impl Results {
    /// Notes the result of a step.
    pub fn note(&mut self, step: StepId, result: StepResult) {
        let added = result.bytes();
        if let Some(replaced) = self.by_step.insert(step, result) {
            // a step that ran again (a loop) replaces its result: count the LIVE results, never the sum of every run
            self.bytes = self.bytes.saturating_sub(replaced.bytes());
        }
        self.bytes = self.bytes.saturating_add(added);
    }

    /// The result of a step, if it ran and reported.
    #[must_use]
    pub fn of(&self, step: &StepId) -> Option<&StepResult> {
        self.by_step.get(step)
    }

    /// All reported bytes so far.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}
