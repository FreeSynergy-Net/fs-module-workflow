//! The door side of the entry: what a login gives and what a call asks.
//!
//! Pattern: Port (the real door client implements it; the rows use a fake).

use fs_core_command::Command;

/// The kind of seat a session has: a person at the keyboard, or an AI seat started by a person (the voucher).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    /// A person.
    Person,
    /// An AI seat: its own marked actor, never the person.
    Ai,
}

/// A refusal with a stable code (`login-needed`, `ai-seat-refused`, `log-failed`, ...); no sentence, no detail about rights.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    code: String,
}

impl Refusal {
    /// A refusal with its code.
    #[must_use]
    pub fn new(code: &str) -> Self {
        Self {
            code: code.to_owned(),
        }
    }

    /// The stable code.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }
}

/// What the entry needs to know of a session the door gave: who acts, for whom, in which seat and which tools are granted.
///
/// The session type belongs to the DOOR (an associated type of [`Door`] that only `login` makes, with a private constructor in the door's
/// own crate and the door's stamp inside it): this crate has no constructor, so nobody can forge a session by naming another actor.
pub trait SessionFacts {
    /// The registered actor.
    fn actor(&self) -> &str;
    /// The person an AI seat answers to.
    fn voucher(&self) -> Option<&str>;
    /// The seat kind.
    fn seat(&self) -> Seat;
    /// Whether the tool is in the granted list (a convenience filter, never a right).
    fn grants(&self, tool: &str) -> bool;
}

/// The door as the entry sees it.
pub trait Door {
    /// The session of this door: only [`Door::login`] makes one.
    type Session: SessionFacts;

    /// Log in as a registered actor. No registered actor, an epoch that moved or a switch that is off is a refusal (`login-needed`).
    ///
    /// # Errors
    /// A [`Refusal`].
    fn login(&self, actor: &str) -> Result<Self::Session, Refusal>;

    /// Ask the door for ONE command with the stamp of the session; the answer is the text of the result.
    ///
    /// # Errors
    /// A [`Refusal`]: the door's closed code; a stale session is `login-needed`.
    fn call(&self, session: &Self::Session, command: &Command) -> Result<String, Refusal>;
}
