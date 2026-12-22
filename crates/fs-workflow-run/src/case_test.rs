//! Pattern: Interpreter + Composite – the test of one `switch` case, over typed values, closed and small.
//!
//! A test looks at the answer of an earlier step, or at ONE typed field that step reported ([`crate::Results`]), and says yes or no.
//! There is no expression language: the closed shapes are `Answer`, `Field` (equals, not equals, at least) and `And` of those. A value of
//! the wrong type is never coerced: the run is REFUSED (R2). Nothing here reads a command or a secret; a `human_only` command is
//! decided by the door, never by a test (M-b).

use fs_kernel_decision::Answer;
use fs_workflow::{MetadataValue, StepId};

use crate::{FieldName, Run};

/// The budget counter: how many field tests one `switch` case may hold (a counter that is not listed allows none).
pub const TEST_TERMS: &str = "test-terms";

/// How a field is compared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compare {
    /// The field is this value (same type).
    Equals(MetadataValue),
    /// The field is not this value (same type).
    NotEquals(MetadataValue),
    /// The field is a whole number of at least this.
    AtLeast(i64),
}

/// Why a test cannot say yes or no: the run is refused with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mismatch {
    /// The field has another type than the test compares (R2).
    Type,
    /// The step reported no such field and the test names no default.
    Missing,
    /// More field tests in one case than the profile allows.
    TooMany,
}

impl Mismatch {
    /// The sentence of the refusal.
    #[must_use]
    pub fn saying(self) -> &'static str {
        match self {
            Self::Type => "a field of a switch test has another type than the test compares",
            Self::Missing => "a switch test reads a field the step did not report",
            Self::TooMany => "a switch case holds more field tests than the run may",
        }
    }
}

/// The test of a case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Test {
    /// The step `of` answered `on`.
    Answer {
        /// The earlier step whose answer is read.
        of: StepId,
        /// The answer this test is for.
        on: Answer,
    },
    /// One typed field of the step `of`.
    Field {
        /// The earlier step.
        of: StepId,
        /// The field it reported.
        field: FieldName,
        /// How it is compared.
        compare: Compare,
        /// Used when the step did not report the field (same type as the compared value).
        default: Option<MetadataValue>,
    },
    /// Every part holds.
    And(Vec<Test>),
}

impl Test {
    /// The earlier steps this test reads.
    #[must_use]
    pub fn reads(&self) -> Vec<&StepId> {
        match self {
            Self::Answer { of, .. } | Self::Field { of, .. } => vec![of],
            Self::And(parts) => parts.iter().flat_map(Self::reads).collect(),
        }
    }

    /// The earlier steps whose ANSWER this test reads (what a `switch` may wait for).
    #[must_use]
    pub fn answer_reads(&self) -> Vec<&StepId> {
        match self {
            Self::Answer { of, .. } => vec![of],
            Self::Field { .. } => Vec::new(),
            Self::And(parts) => parts.iter().flat_map(Self::answer_reads).collect(),
        }
    }

    /// The earlier steps whose reported FIELDS this test reads (each must run before the reader on every path, R1).
    #[must_use]
    pub fn field_reads(&self) -> Vec<&StepId> {
        match self {
            Self::Answer { .. } => Vec::new(),
            Self::Field { of, .. } => vec![of],
            Self::And(parts) => parts.iter().flat_map(Self::field_reads).collect(),
        }
    }

    /// Whether this test IS `of` answering `on`, on its own (a part of an `And` covers nothing: the other parts may fail, so the guard of a
    /// decision call never counts it).
    #[must_use]
    pub fn is_answer(&self, step: &StepId, answer: Answer) -> bool {
        match self {
            Self::Answer { of, on } => of == step && *on == answer,
            Self::And(_) | Self::Field { .. } => false,
        }
    }

    /// How many field tests this holds.
    #[must_use]
    pub fn terms(&self) -> u64 {
        match self {
            Self::Answer { .. } => 0,
            Self::Field { .. } => 1,
            Self::And(parts) => parts.iter().map(Self::terms).sum(),
        }
    }

    /// Whether the test holds in `run`.
    ///
    /// # Errors
    /// [`Mismatch`]: a wrong type, a missing field with no default, or too many field tests.
    pub fn holds(&self, run: &Run) -> Result<bool, Mismatch> {
        if self.terms() > run.budget.limit(TEST_TERMS) {
            return Err(Mismatch::TooMany);
        }
        self.evaluate(run)
    }

    fn evaluate(&self, run: &Run) -> Result<bool, Mismatch> {
        match self {
            Self::Answer { of, on } => Ok(run.answers.of(of) == *on),
            Self::And(parts) => {
                // every part is judged (a mismatch in a later part is refused even when an earlier part fails: no hidden branch)
                let mut all = true;
                for part in parts {
                    all &= part.evaluate(run)?;
                }
                Ok(all)
            }
            Self::Field {
                of,
                field,
                compare,
                default,
            } => {
                let found = run.results().of(of).and_then(|r| r.get(field));
                let value = found.or(default.as_ref()).ok_or(Mismatch::Missing)?;
                compare.apply(value)
            }
        }
    }
}

impl Compare {
    fn apply(&self, value: &MetadataValue) -> Result<bool, Mismatch> {
        match (self, value) {
            (Self::Equals(want), got) => same(want, got),
            (Self::NotEquals(want), got) => same(want, got).map(|eq| !eq),
            (Self::AtLeast(least), MetadataValue::Whole(n)) => Ok(n >= least),
            _ => Err(Mismatch::Type),
        }
    }
}

fn same(want: &MetadataValue, got: &MetadataValue) -> Result<bool, Mismatch> {
    match (want, got) {
        (MetadataValue::Text(a), MetadataValue::Text(b)) => Ok(a == b),
        (MetadataValue::Whole(a), MetadataValue::Whole(b)) => Ok(a == b),
        (MetadataValue::Flag(a), MetadataValue::Flag(b)) => Ok(a == b),
        _ => Err(Mismatch::Type),
    }
}
