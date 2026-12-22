//! Who asks the door to start a run.
//!
//! Pattern: Value object – the kind of seat the door sees; only a person's seat can start a run.

/// The seat of the connection that asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seat {
    /// A person, outside any run: may start a first run.
    Person,
    /// A person's seat inside a run: starts a child run only if its own permit lists [`crate::Command::start`].
    InRun(crate::Permit),
    /// An AI (a bridge seat): never starts a run; it calls step commands one by one without a run.
    Ai,
    /// A bot: starts nothing.
    Bot,
    /// A module's seat: starts nothing.
    Module,
}
