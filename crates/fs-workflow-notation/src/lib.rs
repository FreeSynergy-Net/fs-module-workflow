//! The short TOML form of a flow, read into and written from the plan values.
//!
//! Pattern: Adapter (the short form of a flow to the plan values); the call step and the scan of a reference to the context are the
//! format package `fs-format-fsw` (callers use it directly), the typed reference (`ContextRef`) is the core's.

mod short;

pub use short::{FlowProblem, Limits, Profile, SHORT_KEYS, ShortKeys, read_short, write_short};
