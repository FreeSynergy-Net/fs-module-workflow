//! Pattern: Value Object (closed set) – why a command is not started.

/// Why a command is not started. A closed set: the code is stable, the refusal on the wire carries only the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActRefusal {
    /// The bytes are not a command of the format `fs-command/1`.
    Syntax,
    /// The command is not an Act (a Render never starts a workflow).
    NotAct,
    /// The target is not a workflow.
    NotWorkflow,
    /// A parameter the workflow does not declare.
    UndeclaredInput,
    /// `subject` is not an object id.
    BadSubject,
    /// A required input is absent.
    MissingInput,
    /// An input is a list, and an input of an act is a text.
    ListInput,
}

impl ActRefusal {
    /// The stable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Syntax => "command-syntax",
            Self::NotAct => "not-act",
            Self::NotWorkflow => "not-workflow",
            Self::UndeclaredInput => "input-undeclared",
            Self::BadSubject => "subject-bad",
            Self::MissingInput => "input-missing",
            Self::ListInput => "input-list",
        }
    }
}

impl std::fmt::Display for ActRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for ActRefusal {}
