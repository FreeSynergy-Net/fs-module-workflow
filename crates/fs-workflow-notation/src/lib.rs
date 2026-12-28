//! The step of a workflow as a notation of the one command.
//!
//! Pattern: Adapter (a step table to the one `Command`); the list rule is the one of `fs-core-format-target` (a list is an ordered
//! list of non-empty texts, `[]` is the empty list), so every notation gives the same bytes. References to the context are typed,
//! scanned in one place and resolved by the caller.

mod call;
mod context;
mod error;
mod read;
mod short;

pub use call::CallText;
pub use context::scan_reference;
pub use error::{Problem, WorkflowError};
pub use read::{Arg, CallStep, STEP_MAX, read_call_step};
pub use short::{FlowProblem, Limits, Profile, SHORT_KEYS, ShortKeys, read_short, write_short};

/// The name of this format in a refusal (`workflow-syntax`).
pub const FORMAT_NAME: &str = "workflow";
