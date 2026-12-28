//! Pattern: Value Object (closed set of two) – one `with` argument of a `call` step: its path and where its value comes from.
//!
//! The SHAPE only: a literal text or a core context reference. Reading the value out of a run is the runner's work; a resolved value is
//! DATA and is never read again as a reference. `Debug` and `Display` name the reference, never a value.

use std::fmt;

use fs_core_value::ContextRef;

/// Where the value of an argument comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArgValue {
    /// A literal text.
    Literal(String),
    /// The subject, a named input or a field of an earlier step's answer.
    Reference(ContextRef),
}

/// One argument of a `call` step: the path it fills and where its value comes from.
#[derive(Clone, PartialEq, Eq)]
pub struct Arg {
    path: String,
    value: ArgValue,
}

impl Arg {
    /// A literal argument.
    #[must_use]
    pub fn literal(path: &str, text: &str) -> Self {
        Self::new(path, ArgValue::Literal(text.to_owned()))
    }

    /// An argument read from a context reference.
    #[must_use]
    pub fn reference(path: &str, reference: ContextRef) -> Self {
        Self::new(path, ArgValue::Reference(reference))
    }

    /// An argument of the given value.
    #[must_use]
    pub fn new(path: &str, value: ArgValue) -> Self {
        Self {
            path: path.to_owned(),
            value,
        }
    }

    /// The path the argument fills.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Where the value comes from.
    #[must_use]
    pub fn value(&self) -> &ArgValue {
        &self.value
    }

    /// The literal text, `None` for a reference.
    #[must_use]
    pub fn literal_text(&self) -> Option<&str> {
        match &self.value {
            ArgValue::Literal(text) => Some(text),
            ArgValue::Reference(_) => None,
        }
    }

    /// What is shown of the value: the text of a literal, the canonical text of a reference.
    #[must_use]
    pub fn shown(&self) -> String {
        match &self.value {
            ArgValue::Literal(text) => text.clone(),
            ArgValue::Reference(reference) => reference.text(),
        }
    }

    /// The step whose answer this argument reads, if it reads one.
    #[must_use]
    pub fn context_step(&self) -> Option<&str> {
        match &self.value {
            ArgValue::Reference(ContextRef::Step { step, .. }) => {
                Some(fs_core_value::CheckedName::as_str(step))
            }
            ArgValue::Literal(_) | ArgValue::Reference(_) => None,
        }
    }
}

impl fmt::Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} = {}", self.path, self.shown())
    }
}

impl fmt::Debug for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
