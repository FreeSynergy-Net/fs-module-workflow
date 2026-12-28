//! The log line of a call and the port that writes it.
//!
//! Pattern: Port (the append-only ledger of the starter implements it; later the log module).

use std::fmt;

/// The outcome written with a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The call is about to go to the door (written first).
    Started,
    /// The call was answered.
    Answered,
    /// The call was refused with this stable code.
    Refused(String),
}

/// One line: who, on whose word, which tool, what happened, and the NAMES of the arguments (never a value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    /// The registered actor.
    pub actor: String,
    /// The person the actor answers to.
    pub voucher: Option<String>,
    /// The tool name as called.
    pub tool: String,
    /// The outcome.
    pub outcome: Outcome,
    /// The names of the arguments given.
    pub argument_names: Vec<String>,
}

/// The line could not be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogFailed;

impl fmt::Display for LogFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the call log could not be written")
    }
}

impl std::error::Error for LogFailed {}

/// The place a line is written to.
pub trait CallLog {
    /// Append one line.
    ///
    /// # Errors
    /// [`LogFailed`] when the line is not stored.
    fn record(&self, line: &LogLine) -> Result<(), LogFailed>;
}
