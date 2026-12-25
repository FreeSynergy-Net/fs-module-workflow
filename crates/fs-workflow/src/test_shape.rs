//! Pattern: Value Object (closed set) – the test of one `switch` case, over typed values: the SHAPE only.
//!
//! A test looks at the answer of an earlier step, or at ONE typed field that step reported, and says yes or no. There is no expression
//! language: the closed shapes are `Answer`, `Field` (equals, not equals, at least) and `And` of those. Judging a test against a run is the
//! runner's work (`fs-workflow-run`); a value of the wrong type is never coerced there.

use fs_kernel_decision::Answer;

use crate::{FieldName, MetadataValue, StepId};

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
}
