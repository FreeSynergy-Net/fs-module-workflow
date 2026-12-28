//! The door side of the entry: what a login gives and what a call asks.
//!
//! Pattern: Port (the real door client implements it; the rows use a fake).

use std::collections::BTreeSet;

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

/// What the door gave at login: the registered actor, its seat, the person it answers to, and the tools it is granted.
#[derive(Clone, Debug)]
pub struct Session {
    actor: String,
    voucher: Option<String>,
    seat: Seat,
    granted: BTreeSet<String>,
}

impl Session {
    /// A session as the door built it (only the door's client builds one).
    #[must_use]
    pub fn new(actor: &str, voucher: Option<&str>, seat: Seat, granted: &[&str]) -> Self {
        Self {
            actor: actor.to_owned(),
            voucher: voucher.map(str::to_owned),
            seat,
            granted: granted.iter().map(|tool| (*tool).to_owned()).collect(),
        }
    }

    /// The registered actor.
    #[must_use]
    pub fn actor(&self) -> &str {
        &self.actor
    }

    /// The person an AI seat answers to.
    #[must_use]
    pub fn voucher(&self) -> Option<&str> {
        self.voucher.as_deref()
    }

    /// The seat kind.
    #[must_use]
    pub const fn seat(&self) -> Seat {
        self.seat
    }

    /// Whether the tool is in the granted list (a convenience filter, never a right).
    #[must_use]
    pub fn grants(&self, tool: &str) -> bool {
        self.granted.contains(tool)
    }
}

/// The door as the entry sees it.
pub trait Door {
    /// Log in as a registered actor. No registered actor, an epoch that moved or a switch that is off is a refusal (`login-needed`).
    ///
    /// # Errors
    /// A [`Refusal`].
    fn login(&self, actor: &str) -> Result<Session, Refusal>;

    /// Ask the door for ONE command with the stamp of the session; the answer is the text of the result.
    ///
    /// # Errors
    /// A [`Refusal`]: the door's closed code; a stale session is `login-needed`.
    fn call(&self, session: &Session, command: &Command) -> Result<String, Refusal>;
}
