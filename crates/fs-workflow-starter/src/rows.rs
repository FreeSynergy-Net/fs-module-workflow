//! Pattern: Port – the rows of a workflow as the object host serves them; this crate reads no host.

use fs_core_command::WorkflowName;
use fs_workflow_runner::PlanRows;

/// The rows of a workflow could not be had (a stable code; the wire shows it as a refusal code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowsUnreadable(pub &'static str);

/// The workflows the host holds, as typed rows (the host adapter joins the part tables by `step-id` and types every column).
pub trait WorkflowRows {
    /// The rows of the workflow named `name`, or `None` when there is no such workflow.
    ///
    /// # Errors
    /// [`RowsUnreadable`] when the host cannot serve them or a column does not read.
    fn rows(&self, name: &WorkflowName) -> Result<Option<PlanRows>, RowsUnreadable>;
}
