//! What a caller asks for: a workflow, by name.
//!
//! Pattern: Value object – a request names the workflow and nothing else. The profile a run is started under is named by the
//! workflow OBJECT (its metadata; missing = the shipped default) and resolved by the door: nothing picks its own profile (7a.11).

pub use fs_kernel_types::WorkflowName;

/// A run to start: the workflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartRequest {
    workflow: WorkflowName,
}

impl StartRequest {
    /// A request.
    #[must_use]
    pub fn new(workflow: WorkflowName) -> Self {
        Self { workflow }
    }

    /// The workflow.
    #[must_use]
    pub fn workflow(&self) -> &WorkflowName {
        &self.workflow
    }
}
