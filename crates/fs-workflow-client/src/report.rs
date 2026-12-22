//! How a run ended, as a component needs it.
//!
//! Pattern: Result object – three outcomes only; every refusal is a NAMED code with named params (the module's word, never a
//! sentence), so the component shows its text object `<workflow>.<code>`. `choice-needed` (params: the options) and
//! `match-changed` are refusals with those codes, not extra variants.

use fs_kernel_types::{CommandWord, ObjectId};

/// The outcome of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RunReport {
    /// The run finished: the record it made or changed (if any) and the word of what happened.
    Done {
        /// The record the run points at.
        result: Option<ObjectId>,
        /// What happened, as a word of the module.
        code: CommandWord,
    },
    /// A step or the door refused: the module's code and its named params, unchanged.
    Refused {
        /// The refusal code.
        code: CommandWord,
        /// Named params of the refusal (for the text object).
        params: Vec<(CommandWord, String)>,
    },
    /// The run waits for a person to confirm the named step.
    Waiting {
        /// The step that waits.
        step: CommandWord,
    },
}
