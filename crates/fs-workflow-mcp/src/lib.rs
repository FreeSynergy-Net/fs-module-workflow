//! Pattern: Adapter – the declared inputs of the workflow host become the input schema of the ONE MCP tool that starts a workflow.
//!
//! The tool is the same for every workflow of every module and object (no workflow-specific code): the arguments are `workflow` XOR
//! `module` with `word`, the `subject` and one `inputs` object of texts; the reader of the format crate turns them into the one `Act`
//! command the act handler answers (`read_workflow_start`). This crate only writes the schema a client sees, from what the host declares for
//! ONE workflow (or the free form of the any-workflow tool). The door is the wall: what the schema offers is a convenience, never a right.

mod schema;
mod spec;

pub use schema::{any_start_schema, start_schema};
pub use spec::{BadSchema, ToolSpec};
