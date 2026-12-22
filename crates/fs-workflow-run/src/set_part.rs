//! Pattern: Value Object – the part of a `set` step: ONE named, typed value the run keeps under the step's own id.
//!
//! A `set` writes only the run's own context (A2 S4): no object, no command, no door, never a secret. The value is a typed literal
//! (text, whole number, flag) or a whole `${ $context.<step>.<field> }` reference that copies a typed result (results hold no secret, R3).

use fs_workflow::MetadataValue;

use crate::{ContextRef, FieldName};

/// Where the value of a `set` comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetValue {
    /// A literal, typed by how it is written.
    Literal(MetadataValue),
    /// A typed result of an earlier step (that step must run before this one on every path, R1).
    Context(ContextRef),
}

/// The one field a `set` step keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetPart {
    /// The field name (never the reserved `answer`).
    pub field: FieldName,
    /// The value.
    pub value: SetValue,
}

impl SetPart {
    /// The earlier step this value is copied from, if any.
    #[must_use]
    pub fn reads(&self) -> Option<&fs_workflow::StepId> {
        match &self.value {
            SetValue::Context(reference) => Some(reference.step()),
            SetValue::Literal(_) => None,
        }
    }
}
