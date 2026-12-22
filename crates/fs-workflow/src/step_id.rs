//! Pattern: Value Object under the Layer Supertype `CheckedName` – the id of a step, free text of the source, case kept.

use fs_kernel_types::{CheckedName, TypeProblem};

/// The longest id of a step, in characters.
pub const STEP_ID_MAX: usize = 128;

/// Pattern: Value Object – the id of a step. The names of Serverless Workflow tasks are free (`PR-prepare` exists), so the rule is
/// small: 1 to [`STEP_ID_MAX`] characters, no control character, case kept exactly. Unique in its list is the rule of
/// [`Workflow::add_step`](crate::Workflow::add_step), not of the id.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StepId(String);

impl CheckedName for StepId {
    fn parse(text: &str) -> Result<Self, TypeProblem> {
        if text.is_empty() {
            return Err(TypeProblem::Empty);
        }
        if text.chars().count() > STEP_ID_MAX {
            return Err(TypeProblem::TooLong);
        }
        if text.chars().any(char::is_control) {
            return Err(TypeProblem::Character);
        }
        Ok(Self(text.to_owned()))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for StepId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
