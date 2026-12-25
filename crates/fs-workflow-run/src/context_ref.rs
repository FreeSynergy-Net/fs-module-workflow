//! Pattern: Strategy – the argument source that reads a field an earlier step reported (the typed reference is `fs_workflow::ContextRef`).

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_workflow::{ContextRef, MetadataValue, StepId};

use crate::{ArgSource, Sources};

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
                    self.0.step(),
                    self.0.field().as_str()
                ),
            )
        };
        let value = from
            .results
            .of(self.0.step())
            .and_then(|result| result.get(self.0.field()))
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
