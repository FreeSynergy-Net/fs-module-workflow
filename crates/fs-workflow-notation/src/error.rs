//! What can be wrong with a step.
//!
//! Pattern: Value Object (a closed list of faults, each with the failing place when there is one; the refusal text is derived from
//! it, not written by hand).

use std::fmt;

use fs_core_command::{CommandError, FormatName, Refusal, RefusalCode};

use crate::FORMAT_NAME;

/// The longest piece of an offending place kept in a refusal, in bytes.
const PLACE_MAX: usize = 64;

/// One fault of a step.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem {
    /// The step text is longer than [`crate::STEP_MAX`].
    StepTooLong,
    /// The text is not one TOML table (also: a key given twice).
    NotToml,
    /// A key of the step that this reader does not know.
    KeyUnknown,
    /// The step has no `call`.
    NoCall,
    /// `call` is not a text.
    CallNotText,
    /// `call` is not `function:version@namespace`.
    CallForm,
    /// The function of the call is not a command word.
    CallWord,
    /// The namespace of the call is not a module name.
    CallModule,
    /// The version of the call is empty, too long, or holds a space or a control character.
    CallVersion,
    /// `with` is not a table.
    WithNotTable,
    /// A name in `with` is not a parameter name.
    ParamName,
    /// An argument is neither a text nor a list of texts.
    NotTextOrList,
    /// A list holds an item that is no text.
    ListItemNotText,
    /// A reference to the context that the caller could not resolve.
    ContextUnresolved,
    /// A reference to the context that is not `${ $context.<step>.<field> }`.
    ContextForm,
    /// The command refuses what was read (an empty item, a bound, a name twice).
    Command(CommandError),
}

/// A refused step: the fault and, where it applies, the place it happened in (a key or an argument name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowError {
    problem: Problem,
    place: Option<String>,
}

impl WorkflowError {
    pub(crate) const fn new(problem: Problem) -> Self {
        Self {
            problem,
            place: None,
        }
    }

    pub(crate) fn at(problem: Problem, place: &str) -> Self {
        let cut = place
            .char_indices()
            .map(|(at, c)| at + c.len_utf8())
            .take_while(|end| *end <= PLACE_MAX)
            .last()
            .unwrap_or(0);
        Self {
            problem,
            place: (!place.is_empty()).then(|| place[..cut].to_owned()),
        }
    }

    pub(crate) fn command(error: CommandError, place: &str) -> Self {
        Self::at(Problem::Command(error), place)
    }

    /// The fault.
    #[must_use]
    pub const fn problem(&self) -> &Problem {
        &self.problem
    }

    /// The key or the argument it failed in, when there is one.
    #[must_use]
    pub fn place(&self) -> Option<&str> {
        self.place.as_deref()
    }

    /// The refusal `workflow-syntax` with the failing place as its detail.
    ///
    /// # Panics
    /// Never: the format name is a fixed kebab word.
    #[must_use]
    pub fn refusal(&self) -> Refusal {
        let format = FormatName::parse(FORMAT_NAME).expect("a kebab format name");
        Refusal {
            code: RefusalCode::FormatSyntax(format),
            detail: Some(self.to_string()),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StepTooLong => f.write_str("the step is too long"),
            Self::NotToml => f.write_str("the step is not one TOML table"),
            Self::KeyUnknown => f.write_str("unknown key"),
            Self::NoCall => f.write_str("the step has no call"),
            Self::CallNotText => f.write_str("the call is not a text"),
            Self::CallForm => f.write_str("the call is not function:version@namespace"),
            Self::CallWord => f.write_str("the function of the call is no command word"),
            Self::CallModule => f.write_str("the namespace of the call is no module name"),
            Self::CallVersion => f.write_str("the version of the call"),
            Self::WithNotTable => f.write_str("`with` is not a table"),
            Self::ParamName => f.write_str("parameter name"),
            Self::NotTextOrList => f.write_str("an argument is neither a text nor a list of texts"),
            Self::ListItemNotText => f.write_str("a list item is not a text"),
            Self::ContextUnresolved => f.write_str("a reference to the context is not resolved"),
            Self::ContextForm => f.write_str("a reference to the context is not well formed"),
            Self::Command(error) => error.fmt(f),
        }
    }
}

impl fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.problem.fmt(f)?;
        match &self.place {
            Some(place) => write!(f, " (`{place}`)"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for WorkflowError {}
