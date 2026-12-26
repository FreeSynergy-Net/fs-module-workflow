//! Pattern: Template Method (the order is fixed here; the seat, the clock and the table are plugged in).

use std::sync::Mutex;

use fs_core_command::decode;
use fs_core_connector::{Answer, Handler};
use fs_workflow_programs::{Bounds, ProgramTable};

use crate::answer::{BAD_CALL, NOT_YOUR_SEAT, of_table, refused};
use crate::read::{Call, read};
use crate::{Clock, Seat};

/// The handler of the install push.
pub struct ProgramsHandler<S, C> {
    seat: S,
    clock: C,
    table: Mutex<ProgramTable>,
}

impl<S, C> ProgramsHandler<S, C> {
    /// A handler with an empty table.
    #[must_use]
    pub fn new(seat: S, clock: C, bounds: Bounds) -> Self {
        Self { seat, clock, table: Mutex::new(ProgramTable::new(bounds)) }
    }

    /// Reads the table (a test, or the run start asking the active list).
    pub fn with_table<R>(&self, read_it: impl FnOnce(&ProgramTable) -> R) -> R {
        let table = self.table.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        read_it(&table)
    }
}

impl<V, S: Seat<V>, C: Clock> Handler<V> for ProgramsHandler<S, C> {
    fn handle(&self, call: &V, body: &[u8]) -> Answer {
        if !self.seat.is_package_host(call) {
            return refused(NOT_YOUR_SEAT);
        }
        let Some(asked) = decode(body).ok().and_then(|command| read(&command)) else {
            return refused(BAD_CALL);
        };
        let provenance = self.seat.provenance(call);
        let now = self.clock.now();
        let mut table = self.table.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        table.expire(now);
        of_table(match asked {
            Call::Install { owner, generation, key, programs } => {
                table.install(&owner, generation, key, &programs, provenance, now)
            }
            Call::Commit { owner, generation, key } => table.commit(&owner, generation, key),
            Call::Uninstall { owner, generation } => table.uninstall(&owner, generation),
            Call::Sync { table: generation, page, pages, entries } => {
                table.sync_page(generation, page, pages, entries, &provenance, now)
            }
        })
    }
}
