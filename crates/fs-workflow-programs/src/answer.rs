//! The answers of the table: exactly the words of the contract between the package host and the workflow host.
//!
//! Pattern: Value Object – the typed answer words of the table (`Accepted` or `Refused(reason)`), compared by value.

/// Why a call was refused. `NotYourSeat` and `Unreachable` belong to the callers of this crate (the door's refusal, no reply).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// A generation lower than the one held (or the tombstone of a removal).
    Stale,
    /// A program is held by another owner; nothing changed.
    Owned,
    /// A commit with no staged list of exactly that generation and key.
    UnknownStage,
    /// Too many programs, or a name that is empty, too long or not a plain name.
    Bound,
}

/// The answer of every call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Accepted,
    Refused(Reason),
}
