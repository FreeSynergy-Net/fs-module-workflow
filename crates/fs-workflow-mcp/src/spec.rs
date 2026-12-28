//! The declared tool: name, description and the input schema, checked to be ONE JSON object.
//!
//! Pattern: Value (data only; the transport crates turn it into the tool type of their protocol library).

use std::error::Error;
use std::fmt;

/// The input schema text of the named tool is not one JSON object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadSchema {
    tool: String,
}

impl BadSchema {
    /// The tool whose schema was refused.
    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }
}

impl fmt::Display for BadSchema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bad-schema: {}", self.tool)
    }
}

impl Error for BadSchema {}

/// One declared tool: name, description and the JSON schema of its input as JSON text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolSpec {
    name: String,
    description: String,
    input_schema_json: String,
}

impl ToolSpec {
    /// A tool spec; the schema text must be ONE JSON object (the schema builders of this crate write such text).
    ///
    /// # Errors
    /// [`BadSchema`] when the schema text is not one JSON object.
    pub fn new(name: &str, description: &str, input_schema_json: &str) -> Result<Self, BadSchema> {
        match serde_json::from_str::<serde_json::Value>(input_schema_json) {
            Ok(serde_json::Value::Object(_)) => Ok(Self {
                name: name.to_owned(),
                description: description.to_owned(),
                input_schema_json: input_schema_json.to_owned(),
            }),
            _ => Err(BadSchema {
                tool: name.to_owned(),
            }),
        }
    }

    /// The tool name as the client calls it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What the tool does, in one sentence.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The JSON schema object of the input, as JSON text.
    #[must_use]
    pub fn input_schema_json(&self) -> &str {
        &self.input_schema_json
    }
}
