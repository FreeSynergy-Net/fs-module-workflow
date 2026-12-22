//! What a caller asks for: a workflow, and the permit its profile REQUESTS.
//!
//! Pattern: Value object – a request names things, it grants nothing.

use crate::Permit;

/// The name of a workflow (`object.clone.direct`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowName(String);

impl WorkflowName {
    /// A workflow by name.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// The name as text (the edge: a file, a wire).
    #[must_use]
    pub fn as_text(&self) -> &str {
        &self.0
    }
}

/// A run to start: the workflow and the permit its profile asks for (data of the workflow object; a request only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartRequest {
    workflow: WorkflowName,
    asked: Permit,
}

impl StartRequest {
    /// A request.
    #[must_use]
    pub fn new(workflow: WorkflowName, asked: Permit) -> Self {
        Self { workflow, asked }
    }

    /// The workflow.
    #[must_use]
    pub fn workflow(&self) -> &WorkflowName {
        &self.workflow
    }

    /// The permit the workflow asks for.
    #[must_use]
    pub fn asked(&self) -> &Permit {
        &self.asked
    }
}
