//! Who asks the door to start a run.
//!
//! Pattern: Value object – the kind of seat the door sees; only a person's seat can start a run. The seat inside a run carries only
//! the handle of that run; the door looks up its permit and depth, so a caller cannot claim more than the run really has.

use crate::RunHandle;

/// The seat of the connection that asks (it can grow: the real adapter maps the door's caller kinds).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Seat {
    /// A person, outside any run: may start a first run.
    Person,
    /// A person's seat inside the run `0` (an opaque handle the door looks up): starts a child run only if the permit of that run lists `run.start`.
    InRun(RunHandle),
    /// An AI (a bridge seat): never starts a run; it calls step commands one by one without a run.
    Ai,
    /// A bot: starts nothing.
    Bot,
    /// A module's seat: starts nothing.
    Module,
}
