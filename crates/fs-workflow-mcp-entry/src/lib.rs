//! Pattern: Facade over the door - the one place where an MCP tool call becomes a command and an answer, with no right of its own.
//!
//! The entry is transport free (the stdio server of the process calls [`Entry::call`] and [`Entry::list`]); it holds ONE session of ONE
//! registered actor that the door gave at login, so a call can never run un-narrowed (the session is the only way to build an entry).
//! Rules (cut `CUT-mcp-door-entry-2026-12-27`, section 5 and the rows of section 6):
//! * `list` shows only the tools the session is granted: a convenience; the door is the wall and refuses a word that is not granted even when
//!   the tool is called by name.
//! * Every call is logged BEFORE the answer, with the actor, the voucher, the tool, the outcome code and the NAMES of the arguments, never a
//!   value; a call that cannot be logged is refused (`log-failed`) and the door is not asked; if the outcome cannot be logged the answer is
//!   withheld.
//! * A refusal is a tool error with its stable code, never a protocol error; the caller outside the door hears the same text for every refusal
//!   of the door.

mod door;
mod entry;
mod log;

pub use door::{Door, Refusal, Seat, SessionFacts};
pub use entry::{Entry, ToolResult};
pub use log::{CallLog, LogFailed, LogLine, Outcome};
