//! Pattern: Port – the three things the runner needs from outside, nothing more.

use fs_core_command::{Command, CommandAnswer};
use fs_core_value::{CommandWord, KindName, ModuleName, ObjectId};

use crate::{RunHeader, RunState, StepRecord};

/// Why the wire gave no answer (a stable code; the caller of the run never sees more).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireError(pub &'static str);

/// Sends one command with the CARRIED stamp (`C`: whatever the host holds of the starter's call) and returns the answer. The real
/// implementation is the connector's client; the door judges the stamp on every call.
pub trait Wire<C> {
    /// Sends the command.
    ///
    /// # Errors
    /// [`WireError`] when no answer came.
    fn send(&self, carried: &C, command: &Command) -> Result<CommandAnswer, WireError>;
}

/// Why the log refused a write (a stable code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogRefused(pub &'static str);

/// The record writes of a run (the host adapter writes them as objects; each call is ONE all-or-nothing write).
pub trait RunLog {
    /// Writes the header (state `Running`) and names the run.
    ///
    /// # Errors
    /// [`LogRefused`]; then no run exists.
    fn begin(&self, header: &RunHeader) -> Result<ObjectId, LogRefused>;

    /// Writes the record of one step and moves the run to `state`, in one write.
    ///
    /// # Errors
    /// [`LogRefused`]; then neither changed.
    fn step_done(
        &self,
        run: &ObjectId,
        record: &StepRecord,
        state: RunState,
    ) -> Result<(), LogRefused>;
}

/// What a module declares about one of its words (the part the runner needs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandDeclaration {
    /// The word.
    pub word: CommandWord,
    /// The object kind the word is about.
    pub kind: KindName,
    /// The activity (`Create`, `View` ...).
    pub activity: String,
}

/// The declared words of the installed modules (`fs-core-module` implements it from the module's `catalog/commands.json`).
pub trait CommandDeclarations {
    /// The declaration of a word, or `None` when the module does not declare it.
    fn declaration(&self, module: &ModuleName, word: &CommandWord) -> Option<CommandDeclaration>;
}
