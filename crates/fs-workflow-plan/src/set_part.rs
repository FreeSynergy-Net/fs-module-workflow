//! Pattern: Value Object – the part of a `set` step: ONE named, typed value the run keeps under the step's own id.
//!
//! A `set` writes only the run's own context: no object, no command, no door, never a secret. The value is a typed literal or a whole
//! context reference that copies a typed result.

use fs_core_value::{CheckedName as _, ContextRef};

use crate::{FieldName, TypedValue};

/// What a `set` keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SetValue {
    /// A typed literal.
    Literal(TypedValue),
    /// A copy of a typed result.
    Reference(ContextRef),
}

/// The one named value a `set` step keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetPart {
    /// The name of the field the value is kept under.
    pub field: FieldName,
    /// Where the value comes from.
    pub value: SetValue,
}

impl SetPart {
    /// The step whose answer this part copies, if it copies one.
    #[must_use]
    pub fn reads(&self) -> Option<&str> {
        match &self.value {
            SetValue::Reference(ContextRef::Step { step, .. }) => Some(step.as_str()),
            SetValue::Literal(_) | SetValue::Reference(_) => None,
        }
    }
}
