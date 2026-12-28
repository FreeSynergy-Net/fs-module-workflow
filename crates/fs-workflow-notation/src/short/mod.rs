//! Pattern: Adapter in a Registry - the short TOML form of a workflow flow: [`read_short`] reads it into the plan values, [`write_short`]
//! writes them back. Both use the ONE key table [`SHORT_KEYS`], so they cannot drift apart (a round-trip row proves it) and the docs are
//! generated from the same words (a row compares them).
//!
//! The short notation gives the SAME plan as the Serverless Workflow importer; an import is a draft, never a runnable flow (the module
//! confirms it). Bounds are checked before the TOML is parsed.

mod keys;
mod parts;
mod problem;
mod read;
mod write;

pub use keys::{SHORT_KEYS, ShortKeys};
pub use problem::{FlowProblem, Limits, Profile};
pub use read::read_short;
pub use write::write_short;
