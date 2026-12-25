//! Pattern: Interpreter – judging the test of one `switch` case against a run, over typed values, closed and small.
//!
//! The SHAPE of a test (`fs_workflow::Test`) is data; this file holds only how a run answers it. A value of the wrong type is never
//! coerced: the run is REFUSED (R2). Nothing here reads a command or a secret; a `human_only` command is decided by the door, never by a
//! test (M-b).

use fs_workflow::{Compare, MetadataValue, Test};

use crate::Run;

/// The budget counter: how many field tests one `switch` case may hold (a counter that is not listed allows none).
pub const TEST_TERMS: &str = "test-terms";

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

/// Whether the test holds in `run`.
///
/// # Errors
/// [`Mismatch`]: a wrong type, a missing field with no default, or too many field tests.
pub fn holds(test: &Test, run: &Run) -> Result<bool, Mismatch> {
    if test.terms() > run.budget.limit(TEST_TERMS) {
        return Err(Mismatch::TooMany);
    }
    evaluate(test, run)
}

fn evaluate(test: &Test, run: &Run) -> Result<bool, Mismatch> {
    match test {
        Test::Answer { of, on } => Ok(crate::answer_edge::step_answer(run.answers.of(of)) == *on),
        Test::And(parts) => {
            // every part is judged (a mismatch in a later part is refused even when an earlier part fails: no hidden branch)
            let mut all = true;
            for part in parts {
                all &= evaluate(part, run)?;
            }
            Ok(all)
        }
        Test::Field {
            of,
            field,
            compare,
            default,
        } => {
            let found = run.results().of(of).and_then(|r| r.get(field));
            let value = found.or(default.as_ref()).ok_or(Mismatch::Missing)?;
            apply(compare, value)
        }
    }
}

fn apply(compare: &Compare, value: &MetadataValue) -> Result<bool, Mismatch> {
    match (compare, value) {
        (Compare::Equals(want), got) => same(want, got),
        (Compare::NotEquals(want), got) => same(want, got).map(|eq| !eq),
        (Compare::AtLeast(least), MetadataValue::Whole(n)) => Ok(n >= least),
        _ => Err(Mismatch::Type),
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
