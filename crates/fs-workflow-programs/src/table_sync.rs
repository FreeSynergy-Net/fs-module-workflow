//! The sync half of the table: a whole-table replace and the paged form of it.
//!
//! Pattern: Memento – the pages of one sync are kept aside and nothing changes until the last page has arrived.

use std::collections::{BTreeMap, BTreeSet};

use fs_core_value::ProgramName;

use crate::answer::{Answer, Reason};
use crate::names::{Generation, Owner, Provenance, TableGeneration};
use crate::table::{Active, ProgramTable};

/// One entry of a full sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncEntry {
    pub owner: Owner,
    pub generation: Generation,
    pub programs: Vec<String>,
}

/// The pages of one sync that have arrived; nothing of them is applied before the last page.
#[derive(Debug, Clone)]
pub(crate) struct PendingSync {
    pub(crate) table_generation: TableGeneration,
    pub(crate) pages: u32,
    pub(crate) arrived: BTreeMap<u32, Vec<SyncEntry>>,
    pub(crate) since: u64,
}

impl ProgramTable {
    /// Replaces the whole table. Checked whole first: a stale table or entry, a bound, or a program two owners claim refuses all.
    pub fn sync(
        &mut self,
        table_generation: TableGeneration,
        entries: &[SyncEntry],
        provenance: &Provenance,
    ) -> Answer {
        if self.seen.is_some_and(|seen| table_generation < seen) {
            return Answer::Refused(Reason::Stale);
        }
        let mut checked = Vec::with_capacity(entries.len());
        let mut claimed: BTreeMap<ProgramName, &Owner> = BTreeMap::new();
        for entry in entries {
            if self
                .held(&entry.owner)
                .is_some_and(|held| entry.generation < held)
            {
                return Answer::Refused(Reason::Stale);
            }
            let programs = match self.read_programs(&entry.programs) {
                Ok(programs) => programs,
                Err(reason) => return Answer::Refused(reason),
            };
            for name in &programs {
                if claimed
                    .insert(name.clone(), &entry.owner)
                    .is_some_and(|other| other != &entry.owner)
                {
                    return Answer::Refused(Reason::Owned);
                }
            }
            checked.push((&entry.owner, entry.generation, programs));
        }
        let removed: Vec<(Owner, Generation)> = self
            .active
            .iter()
            .filter(|(owner, _)| !checked.iter().any(|(named, _, _)| named == owner))
            .map(|(owner, entry)| (owner.clone(), entry.generation))
            .collect();
        for (owner, generation) in removed {
            self.tombstones.insert(owner, generation);
        }
        self.active.clear();
        self.staged.clear();
        for (owner, generation, programs) in checked {
            self.active.insert(
                owner.clone(),
                Active {
                    generation,
                    key: None,
                    programs,
                    provenance: provenance.clone(),
                },
            );
        }
        self.note_seen(table_generation);
        Answer::Accepted
    }

    /// Takes one page of a sync. The pages of one table generation are kept and NOTHING changes until the last has arrived; then the
    /// whole table is replaced at once (as by [`Self::sync`]). The same page again changes nothing; a newer table generation drops the
    /// pages of an older one; a lower one than the highest seen (or than the pages held) is stale.
    pub fn sync_page(
        &mut self,
        table_generation: TableGeneration,
        page: u32,
        pages: u32,
        entries: Vec<SyncEntry>,
        provenance: &Provenance,
        now: u64,
    ) -> Answer {
        if pages == 0
            || pages > self.bounds.sync_pages
            || page == 0
            || page > pages
            || entries.len() > self.bounds.packages_per_page
        {
            return Answer::Refused(Reason::Bound);
        }
        if self.seen.is_some_and(|seen| table_generation < seen) {
            return Answer::Refused(Reason::Stale);
        }
        match &self.pending {
            Some(held) if table_generation < held.table_generation => {
                return Answer::Refused(Reason::Stale);
            }
            Some(held) if table_generation > held.table_generation => self.pending = None,
            _ => {}
        }
        let held = self.pending.get_or_insert_with(|| PendingSync {
            table_generation,
            pages,
            arrived: BTreeMap::new(),
            since: now,
        });
        if held.pages != pages {
            return Answer::Refused(Reason::Bound);
        }
        if let Some(earlier) = held.arrived.get(&page) {
            return if *earlier == entries {
                Answer::Accepted
            } else {
                Answer::Refused(Reason::Stale)
            };
        }
        held.arrived.insert(page, entries);
        if u32::try_from(held.arrived.len()).ok() != Some(pages) {
            return Answer::Accepted;
        }
        let all: Vec<SyncEntry> = held.arrived.values().flatten().cloned().collect();
        self.pending = None;
        let owners: BTreeSet<&Owner> = all.iter().map(|entry| &entry.owner).collect();
        if owners.len() != all.len() {
            return Answer::Refused(Reason::Bound);
        }
        self.sync(table_generation, &all, provenance)
    }
}
