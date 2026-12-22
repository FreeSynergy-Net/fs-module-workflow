//! What a caller asks for: a workflow, and the permit its profile REQUESTS.
//!
//! Pattern: Value object – a request names things, it grants nothing.

use crate::Permit;
pub use fs_kernel_types::WorkflowName;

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
