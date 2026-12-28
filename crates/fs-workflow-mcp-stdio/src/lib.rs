//! Pattern: Adapter (the transport of the entry: MCP over stdio by the stock `rmcp` crate, used unchanged; no right of its own).
//!
//! The transport-free [`Entry`] of `fs-workflow-mcp-entry` does the work; this crate only carries it.
//! Rules (cut `CUT-mcp-door-entry-2026-12-27`, sections 5 and 6):
//! * `tools/list` answers the declared tools filtered by [`Entry::list`]: a convenience, never a right.
//! * `tools/call` hands the tool name and the arguments (JSON text) to [`Entry::call`] BY NAME, even for a name the server did not list:
//!   the door is the wall, this server trusts no list.
//! * A refusal is an MCP tool result with `isError`, never a protocol error; a call that does not read is the tool error `mcp-syntax`.
//!
//! The entry is synchronous: the handler holds it behind an `Arc` and runs every call in `spawn_blocking`; a panic or join error of that
//! task is the tool error `entry-failed`, never a protocol error and never a hang. The declared tools are `fs_workflow_mcp::ToolSpec`.
//!
//! The composition root (the process that opens the session and calls [`serve_stdio`]) comes later; this crate is a library only.

mod handler;
mod serve;
mod tool;

pub use serve::{ServeError, serve_on, serve_stdio};
