//! Pattern: Value Object (parse, don't validate) + Strategy – the reference `${ $context.<step>.<field> }`: a field an earlier step reported.
//!
//! Same floors as [`InputRef`](crate::InputRef): the WHOLE value, a checked step id and a checked field name, nothing else. The step must
//! dominate the reading step (checked at the start of the run, [`Dominators`](crate::Dominators)); a field the step did not report refuses
//! at run time, naming step and field, never the value. A result is not input: any initiator may read it, because it only holds what the
//! door gave THIS caller's link (taint marking is a card before input opens to AI seats).

use std::fmt;

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_types::CheckedName as _;
use fs_workflow::{MetadataValue, StepId};

use crate::{ArgSource, FieldName, Sources};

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

/// Pattern: Strategy – a field an earlier step reported.
#[derive(Debug)]
pub struct Context(pub ContextRef);

impl ArgSource for Context {
    fn resolve(&self, from: &Sources<'_>) -> Result<String, Refusal> {
        let gone = || {
            Refusal::saying(
                &kinds::BAD_ARGUMENTS,
                &format!(
                    "step `{}` reported no field `{}` (yet)",
                    self.0.step,
                    self.0.field.as_str()
                ),
            )
        };
        let value = from
            .results
            .of(&self.0.step)
            .and_then(|result| result.get(&self.0.field))
            .ok_or_else(gone)?;
        Ok(match value {
            MetadataValue::Text(text) => text.clone(),
            MetadataValue::Whole(whole) => whole.to_string(),
            MetadataValue::Flag(flag) => flag.to_string(),
            _ => return Err(gone()),
        })
    }

    fn shown(&self) -> String {
        self.0.to_string()
    }

    fn context_step(&self) -> Option<&StepId> {
        Some(self.0.step())
    }
}
