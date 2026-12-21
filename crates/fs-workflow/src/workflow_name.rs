//! Pattern: Adapter (deprecated alias) – `WorkflowName` moved to `fs-kernel-types`; this name stays one release as the same type.

/// The longest name of a workflow, in bytes.
#[deprecated(since = "0.0.4", note = "use fs_kernel_types::WORKFLOW_NAME_MAX")]
pub const WORKFLOW_NAME_MAX: usize = fs_kernel_types::WORKFLOW_NAME_MAX;

/// Pattern: Adapter – the name of a workflow. The same type as `fs_kernel_types::WorkflowName`; it takes every name the old
/// type took (hyphenated words) and the dotted form too.
#[deprecated(since = "0.0.4", note = "use fs_kernel_types::WorkflowName")]
pub type WorkflowName = fs_kernel_types::WorkflowName;
