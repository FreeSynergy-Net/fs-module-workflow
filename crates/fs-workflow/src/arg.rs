//! Pattern: Value Object (closed set of three) – one `with` argument of a `call` step: its name and where its value comes from.
//!
//! The SHAPE only: a literal text, a field of the run's subject (`${ .input.<field> }`) or a field an earlier step reported
//! (`${ $context.<step>.<field> }`). Reading the value out of a run is the runner's work (`fs-workflow-run`); a resolved value is DATA and
//! is never read again as a reference (F6). The `Debug` and `Display` of an argument name the reference, never a value (F4).

use std::fmt;

use crate::{ContextRef, InputRef, StepId};

/// Where the value of an argument comes from. A new kind (a step result of another shape) is an added arm, never a breaking change.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArgValue {
    /// The text written in the flow file.
    Literal(String),
    /// A field of the run's subject.
    Input(InputRef),
    /// A field an earlier step reported.
    Context(ContextRef),
}

/// One `with` argument: its name and where its value comes from.
#[derive(Clone, PartialEq, Eq)]
pub struct Arg {
    path: String,
    value: ArgValue,
}

impl Arg {
    /// The argument `path` = the literal `text`.
    #[must_use]
    pub fn literal(path: &str, text: &str) -> Self {
        Self::new(path, ArgValue::Literal(text.to_owned()))
    }

    /// The argument `path` = the input field `reference` names.
    #[must_use]
    pub fn input(path: &str, reference: InputRef) -> Self {
        Self::new(path, ArgValue::Input(reference))
    }

    /// The argument `path` = a field an earlier step reported.
    #[must_use]
    pub fn context(path: &str, reference: ContextRef) -> Self {
        Self::new(path, ArgValue::Context(reference))
    }

    /// The argument `path` from any kind of value.
    #[must_use]
    pub fn new(path: &str, value: ArgValue) -> Self {
        Self {
            path: path.to_owned(),
            value,
        }
    }

    /// The name of the argument.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Where the value comes from.
    #[must_use]
    pub fn value(&self) -> &ArgValue {
        &self.value
    }

    /// The text of a literal argument; `None` for an input or context reference (the typed answer, never a parse of `Debug` text).
    #[must_use]
    pub fn literal_text(&self) -> Option<&str> {
        match &self.value {
            ArgValue::Literal(text) => Some(text),
            ArgValue::Input(_) | ArgValue::Context(_) => None,
        }
    }

    /// The value as it is written (a reference, never a resolved value): what logs and `Debug` show.
    #[must_use]
    pub fn shown(&self) -> String {
        match &self.value {
            ArgValue::Literal(text) => text.clone(),
            ArgValue::Input(reference) => reference.to_string(),
            ArgValue::Context(reference) => reference.to_string(),
        }
    }

    /// How many input references it is (0 for a literal or a context reference): the count a profile limits per step.
    #[must_use]
    pub fn references(&self) -> usize {
        usize::from(matches!(self.value, ArgValue::Input(_)))
    }

    /// The step whose result the argument reads, if it reads one (the start check demands that step dominates the reader).
    #[must_use]
    pub fn context_step(&self) -> Option<&StepId> {
        match &self.value {
            ArgValue::Context(reference) => Some(reference.step()),
            ArgValue::Literal(_) | ArgValue::Input(_) => None,
        }
    }
}

impl fmt::Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} = {}", self.path, self.shown())
    }
}

impl fmt::Debug for Arg {
    /// As written, `path = value or reference`: a log of a plan never holds more than the flow file does (F4).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
