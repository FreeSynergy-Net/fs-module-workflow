//! Pattern: Adapter – the declared inputs of the workflow host become the input schema of the ONE MCP tool that starts a workflow.
//!
//! The tool is the same for every workflow of every module and object (no workflow-specific code): the arguments are `workflow` XOR
//! `module` with `word`, the `subject` and one `inputs` object of texts; the reader of the format crate turns them into the one `Act`
//! command the act handler answers (`read_workflow_start`). This crate only writes the schema a client sees, from what the host declares for
//! ONE workflow (or the free form of the any-workflow tool). The door is the wall: what the schema offers is a convenience, never a right.

use fs_core_command::WorkflowName;
use fs_core_format_mcp::{McpError, SchemaInput, SchemaTarget, workflow_start_schema};
use fs_workflow_act::DeclaredInput;
use fs_workflow_act_handler::Workflows;

/// The schema of the tool that starts any workflow (the inputs are free text, which ones exist depends on the workflow chosen).
///
/// # Errors
/// An [`McpError`] of the schema builder (cannot happen for the free form, kept as the builder's own result).
pub fn any_start_schema() -> Result<String, McpError> {
    workflow_start_schema(SchemaTarget::Any)
}

/// The schema of the tool of ONE workflow, from the inputs its plan declares; `None` when the host knows no such workflow.
///
/// The `subject` is a fixed argument of the tool, so it is not an `inputs` property: a declared `subject` only marks that the start
/// needs the record. Every other declared input is a text property, listed as required when the workflow requires it.
///
/// # Errors
/// An [`McpError`] when a declared input is no parameter name or is declared twice.
pub fn start_schema<V>(
    workflows: &impl Workflows<V>,
    workflow: &WorkflowName,
) -> Option<Result<String, McpError>> {
    let declared = workflows.declared_inputs(workflow)?;
    Some(schema_of(workflow, &declared))
}

fn schema_of(workflow: &WorkflowName, declared: &[DeclaredInput]) -> Result<String, McpError> {
    let inputs: Vec<SchemaInput<'_>> = declared
        .iter()
        .filter(|d| !d.name.is_subject())
        .map(|d| SchemaInput {
            name: d.name.as_str(),
            required: d.required,
        })
        .collect();
    workflow_start_schema(SchemaTarget::Workflow {
        name: workflow.as_str(),
        inputs: &inputs,
    })
}
