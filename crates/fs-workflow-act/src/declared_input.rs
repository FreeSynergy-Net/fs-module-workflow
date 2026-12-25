//! Pattern: Value Object – one input a workflow declares: its name and whether a start must give it.

use fs_core_command::ParamName;

/// An input of a workflow, as its plan reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredInput {
    /// The name (`.input.<name>` in the plan; `subject` for the record the action is about).
    pub name: ParamName,
    /// Whether a start must give it: an absent required input is refused before a run exists.
    pub required: bool,
}

impl DeclaredInput {
    /// A required input.
    #[must_use]
    pub fn required(name: ParamName) -> Self {
        Self {
            name,
            required: true,
        }
    }

    /// An input a start may leave out.
    #[must_use]
    pub fn optional(name: ParamName) -> Self {
        Self {
            name,
            required: false,
        }
    }
}
