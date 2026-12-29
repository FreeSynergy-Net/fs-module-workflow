//! Pattern: Port – the three things the runner needs from outside, nothing more.

use fs_core_command::{Command, CommandAnswer};
use fs_core_value::{CommandWord, KindName, ModuleName, ObjectId, Reference};

use crate::{InitiatorKind, RunHeader, RunState, StepRecord};

/// Why the wire gave no answer (a stable code; the caller of the run never sees more).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireError(pub &'static str);

/// Who ordered the run, as the door states it: the principal of the verified call that started it. Implemented by the door adapter for
/// the host's verified call; the runner never takes a person from anywhere else (an audit line cannot name a free parameter).
pub trait Origin {
    /// The person who gave the order.
    fn principal(&self) -> Reference;

    /// What kind of actor gave the order, as the door verified it (never a free parameter; a door that cannot tell says `Bot`).
    fn kind(&self) -> InitiatorKind;
}

/// The connections of the workflow host to the modules. A stamp belongs to ONE connection and its peer, and a host never passes a
/// caller's stamp on: the host asks the door once per connection for its OWN stamp (acting = run, the principal taken by the door from
/// the stamp of the verified call the run starts from, `origin`), so the stamp lives in the connection and never in the runner.
pub trait Wire<O> {
    /// The open connection to one module.
    type Link: Link;

    /// Opens the connection to `module` for the run `run`, which starts from the verified call `origin`.
    ///
    /// # Errors
    /// [`WireError`] when the door or the module gave no connection.
    fn connect(
        &self,
        module: &ModuleName,
        run: &Reference,
        origin: &O,
    ) -> Result<Self::Link, WireError>;
}

/// One open connection to a module.
pub trait Link {
    /// Sends one command and returns the answer.
    ///
    /// # Errors
    /// [`WireError`] when no answer came.
    fn send(&self, command: &Command) -> Result<CommandAnswer, WireError>;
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
    /// Whether the word is a declared operator: it answers an `Output` that is a canonical `Outcome` (the flag of `commands.toml`).
    /// Only the answer of such a word may steer a `switch`.
    pub outcome: bool,
    /// Data the door or the sheet fills (default `false`): only a person may start a run that calls the word (an AI seat or a bot is
    /// refused the whole plan, `initiator-refused`).
    pub human_only: bool,
    /// Data the door or the sheet fills (default `false`): no AI seat may start a run that calls the word, whatever else it may do.
    pub ai_forbidden: bool,
}

/// The declared words of the installed modules (`fs-core-module` implements it from the module's `catalog/commands.json`).
pub trait CommandDeclarations {
    /// The declaration of a word, or `None` when the module does not declare it.
    fn declaration(&self, module: &ModuleName, word: &CommandWord) -> Option<CommandDeclaration>;
}
