//! The declared tool list: what the server may show a client.
//!
//! Pattern: Value (data only; the schemas come from `fs-workflow-mcp`).

use std::sync::Arc;

use rmcp::model::{JsonObject, Tool};

use crate::serve::ServeError;

/// One declared tool: name, description and the JSON schema of its input as JSON text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolSpec {
    /// The tool name as the client calls it.
    pub name: String,
    /// What the tool does, in one sentence.
    pub description: String,
    /// The JSON schema object of the input, as JSON text.
    pub input_schema_json: String,
}

impl ToolSpec {
    /// The MCP tool of this spec.
    ///
    /// # Errors
    /// [`ServeError::BadSchema`] when the schema text is not one JSON object.
    pub(crate) fn to_tool(&self) -> Result<Tool, ServeError> {
        let schema: JsonObject = serde_json::from_str(&self.input_schema_json)
            .map_err(|_| ServeError::BadSchema(self.name.clone()))?;
        Ok(Tool::new(
            self.name.clone(),
            self.description.clone(),
            Arc::new(schema),
        ))
    }
}
