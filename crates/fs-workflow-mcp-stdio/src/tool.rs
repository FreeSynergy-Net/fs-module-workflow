//! The ONE conversion from a declared tool to the tool type of `rmcp`.
//!
//! Pattern: Adapter (the `ToolSpec` comes from `fs-workflow-mcp`; only this crate knows the protocol library).

use std::sync::Arc;

use fs_workflow_mcp::ToolSpec;
use rmcp::model::{JsonObject, Tool};

use crate::serve::ServeError;

/// The MCP tool of a spec.
///
/// # Errors
/// [`ServeError::BadSchema`] when the schema text is not one JSON object (a spec made by `ToolSpec::new` always is).
pub(crate) fn tool_of(spec: &ToolSpec) -> Result<Tool, ServeError> {
    let schema: JsonObject = serde_json::from_str(spec.input_schema_json())
        .map_err(|_| ServeError::BadSchema(spec.name().to_owned()))?;
    Ok(Tool::new(
        spec.name().to_owned(),
        spec.description().to_owned(),
        Arc::new(schema),
    ))
}
