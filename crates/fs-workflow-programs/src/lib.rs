//! The table of programs that installed packages own, for the workflow host (the receiving half of the install push).
//!
//! The package host pushes four calls: stage a list, commit it, remove it, or replace the whole table. This crate holds the rules
//! and nothing else: it knows no clock (the caller passes `now`), no storage and no wire, so every rule is a row.
//!
//! * One owner per program, the owner being the pair (kind, package). A call is checked WHOLE before anything is written.
//! * A lower generation than the held one (or than a removal's tombstone) is refused as stale.
//! * A flow runs only for a program in the ACTIVE list; a staged list is not active until committed.
//! * A staged list that is never committed is dropped by the next sync or when it is older than the stage bound.
//!
//! Pattern: State machine over one table; every call answers `Accepted` or `Refused(reason)`, never a half write.

mod answer;
mod bounds;
mod names;
mod table;
mod table_sync;

pub use answer::{Answer, Reason};
pub use bounds::Bounds;
pub use names::{Generation, Origin, Owner, Provenance, StageKey, TableGeneration};
pub use table::ProgramTable;
pub use table_sync::SyncEntry;
