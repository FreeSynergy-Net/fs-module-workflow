//! The notation spelling of a reference to the context of a run: `${ ... }` as the WHOLE text of a value.
//!
//! Pattern: Adapter (notation spelling to the core `ContextRef`) - the ONE scanner of the spelling; the type is the core's
//! (`fs_core_value::ContextRef`, one for the plan and for every notation), the run resolves it in one place when the command is made.
//!
//! Spellings read: `${ $context.<step>.<field>[.<field>...] }` (the call notation), and the core forms `${ .subject }`, `${ .input.<name> }`,
//! `${ .step.<step>.<field> }` (the Serverless Workflow spelling). Anything else that starts with `${` and ends with `}` is refused.

use fs_core_value::ContextRef;

use crate::error::{Problem, WorkflowError};

/// The reference when `text` IS one, whole; `Ok(None)` for any other text.
///
/// # Errors
/// [`Problem::ContextForm`] for a text that starts like a reference (`${`) and ends like one (`}`) but is not well formed.
pub fn scan_reference(text: &str) -> Result<Option<ContextRef>, WorkflowError> {
    let Some(inner) = text.strip_prefix("${").and_then(|t| t.strip_suffix('}')) else {
        return Ok(None);
    };
    let form = |_| WorkflowError::new(Problem::ContextForm);
    let inner = inner.trim();
    let core = match inner.strip_prefix("$context.") {
        Some(rest) => format!(".step.{rest}"),
        None => inner.to_owned(),
    };
    ContextRef::parse(&core).map(Some).map_err(form)
}
