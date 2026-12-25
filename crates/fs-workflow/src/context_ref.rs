//! Pattern: Value Object (parse, don't validate) – the reference `${ $context.<step>.<field> }`: a field an earlier step reported.
//!
//! Same floors as [`InputRef`](crate::InputRef): the WHOLE value, a checked step id and a checked field name, nothing else. The step must
//! dominate the reading step (checked at the start of the run); a field the step did not report refuses at run time, naming step and
//! field, never the value. Reading it is the runner's work (`fs-workflow-run`); this crate holds only the typed reference.

use std::fmt;

use fs_kernel_types::CheckedName as _;

use crate::{FieldName, StepId};

/// Pattern: Value Object – `${ $context.<step>.<field> }` read once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextRef {
    step: StepId,
    field: FieldName,
}

impl ContextRef {
    /// The reference when `text` IS one, whole.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let inner = text.strip_prefix("${")?.strip_suffix('}')?.trim();
        let rest = inner.strip_prefix("$context.")?;
        let (step, field) = rest.rsplit_once('.')?;
        Some(Self {
            step: StepId::parse(step).ok()?,
            field: FieldName::parse(field)?,
        })
    }

    /// The field it reads.
    #[must_use]
    pub fn field(&self) -> &FieldName {
        &self.field
    }

    /// The step it reads.
    #[must_use]
    pub fn step(&self) -> &StepId {
        &self.step
    }
}

impl fmt::Display for ContextRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "${{ $context.{}.{} }}", self.step, self.field.as_str())
    }
}
