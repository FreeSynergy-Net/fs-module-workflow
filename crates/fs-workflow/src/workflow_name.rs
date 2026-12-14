//! Pattern: Value Object under the Layer Supertype `CheckedName` – the name of a workflow (`ff-and-tag`), checked once.

use crate::words::lower_words;
use fs_types::{CheckedName, TypeProblem};

/// The longest name of a workflow, in bytes.
pub const WORKFLOW_NAME_MAX: usize = 64;

/// Pattern: Value Object – the name of a workflow: lower-case words joined by `-`, the first a letter, at most
/// [`WORKFLOW_NAME_MAX`] bytes. It is the KEY, not the title a person reads. An alias (an old name) is the same type.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkflowName(String);

impl CheckedName for WorkflowName {
    fn parse(text: &str) -> Result<Self, TypeProblem> {
        lower_words(text, WORKFLOW_NAME_MAX)?;
        Ok(Self(text.to_owned()))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for WorkflowName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
