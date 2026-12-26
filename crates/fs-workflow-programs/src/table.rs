//! The table itself: active lists, staged lists, tombstones and the highest table generation applied.

use std::collections::{BTreeMap, BTreeSet};

use crate::answer::{Answer, Reason};
use crate::bounds::Bounds;
use fs_core_value::{CheckedName as _, ProgramName};

use crate::names::{Generation, Owner, Provenance, StageKey, TableGeneration};

#[derive(Debug, Clone)]
struct Staged {
    generation: Generation,
    key: StageKey,
    programs: BTreeSet<ProgramName>,
    since: u64,
    provenance: Provenance,
}

#[derive(Debug, Clone)]
struct Active {
    generation: Generation,
    key: Option<StageKey>,
    programs: BTreeSet<ProgramName>,
    provenance: Provenance,
}

/// One entry of a full sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncEntry {
    pub owner: Owner,
    pub generation: Generation,
    pub programs: Vec<String>,
}

/// The pages of one sync that have arrived; nothing of them is applied before the last page.
#[derive(Debug, Clone)]
struct PendingSync {
    table_generation: TableGeneration,
    pages: u32,
    arrived: BTreeMap<u32, Vec<SyncEntry>>,
    since: u64,
}

/// The programs of the installed packages, as pushed by the package host.
#[derive(Debug, Clone, Default)]
pub struct ProgramTable {
    bounds: Bounds,
    active: BTreeMap<Owner, Active>,
    staged: BTreeMap<Owner, Staged>,
    tombstones: BTreeMap<Owner, Generation>,
    seen: Option<TableGeneration>,
    pending: Option<PendingSync>,
}

impl ProgramTable {
    /// An empty table with the given bounds.
    #[must_use]
    pub fn new(bounds: Bounds) -> Self {
        Self {
            bounds,
            ..Self::default()
        }
    }

    /// The highest generation this table knows for the owner: active or removed.
    fn held(&self, owner: &Owner) -> Option<Generation> {
        let active = self.active.get(owner).map(|entry| entry.generation);
        let removed = self.tombstones.get(owner).copied();
        active.max(removed)
    }

    fn read_programs(&self, names: &[String]) -> Result<BTreeSet<ProgramName>, Reason> {
        if names.len() > self.bounds.programs_per_package {
            return Err(Reason::Bound);
        }
        names
            .iter()
            .map(|name| ProgramName::parse(name).map_err(|_| Reason::Bound))
            .collect()
    }

    /// The owner that holds the program in an active or staged list, other than `except`.
    fn holder_other_than(&self, name: &ProgramName, except: &[&Owner]) -> bool {
        let active = self
            .active
            .iter()
            .any(|(owner, entry)| !except.contains(&owner) && entry.programs.contains(name));
        let staged = self
            .staged
            .iter()
            .any(|(owner, entry)| !except.contains(&owner) && entry.programs.contains(name));
        active || staged
    }

    /// Stages the list; it is not active before [`Self::commit`]. The same generation and key again changes nothing.
    pub fn install(
        &mut self,
        owner: &Owner,
        generation: Generation,
        key: StageKey,
        programs: &[String],
        provenance: Provenance,
        now: u64,
    ) -> Answer {
        let programs = match self.read_programs(programs) {
            Ok(programs) => programs,
            Err(reason) => return Answer::Refused(reason),
        };
        if self.held(owner).is_some_and(|held| generation < held) {
            return Answer::Refused(Reason::Stale);
        }
        if self
            .staged
            .get(owner)
            .is_some_and(|staged| staged.generation == generation && staged.key == key)
        {
            return Answer::Accepted;
        }
        if programs
            .iter()
            .any(|name| self.holder_other_than(name, &[owner]))
        {
            return Answer::Refused(Reason::Owned);
        }
        self.staged.insert(
            owner.clone(),
            Staged {
                generation,
                key,
                programs,
                since: now,
                provenance,
            },
        );
        Answer::Accepted
    }

    /// Makes the staged list of exactly this generation and key active. Again with the committed pair changes nothing.
    pub fn commit(&mut self, owner: &Owner, generation: Generation, key: StageKey) -> Answer {
        if self.held(owner).is_some_and(|held| generation < held) {
            return Answer::Refused(Reason::Stale);
        }
        let matches = self
            .staged
            .get(owner)
            .is_some_and(|staged| staged.generation == generation && staged.key == key);
        if !matches {
            let again = self
                .active
                .get(owner)
                .is_some_and(|entry| entry.generation == generation && entry.key == Some(key));
            return if again {
                Answer::Accepted
            } else {
                Answer::Refused(Reason::UnknownStage)
            };
        }
        if let Some(staged) = self.staged.remove(owner) {
            self.active.insert(
                owner.clone(),
                Active {
                    generation,
                    key: Some(key),
                    programs: staged.programs,
                    provenance: staged.provenance,
                },
            );
        }
        Answer::Accepted
    }

    /// Removes the staged and the active list when the generation is not lower than the one held; leaves a tombstone.
    pub fn uninstall(&mut self, owner: &Owner, generation: Generation) -> Answer {
        if self.held(owner).is_some_and(|held| generation < held) {
            return Answer::Refused(Reason::Stale);
        }
        let had_active = self.active.remove(owner).is_some();
        let had_staged = self.staged.remove(owner).is_some();
        if had_active || had_staged {
            let kept = self.tombstones.get(owner).copied().max(Some(generation));
            if let Some(kept) = kept {
                self.tombstones.insert(owner.clone(), kept);
            }
        }
        Answer::Accepted
    }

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

    /// Raises the highest table generation seen. The caller does it after an ACCEPTED install, commit or uninstall (a sync does it
    /// itself), so a late old sync can never remove what a newer job installed.
    pub fn note_seen(&mut self, table_generation: TableGeneration) {
        self.seen = self.seen.max(Some(table_generation));
    }

    /// Drops staged lists older than the stage bound.
    pub fn expire(&mut self, now: u64) {
        let bound = self.bounds.stage_seconds;
        self.staged
            .retain(|_, staged| now.saturating_sub(staged.since) < bound);
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| now.saturating_sub(pending.since) >= bound)
        {
            self.pending = None;
        }
    }

    /// The owner of the program when it is in an ACTIVE list; a staged list never counts.
    #[must_use]
    pub fn active_owner(&self, name: &ProgramName) -> Option<&Owner> {
        self.active
            .iter()
            .find(|(_, entry)| entry.programs.contains(name))
            .map(|(owner, _)| owner)
    }

    /// Who caused the active list of the owner (kept so an AI-started install stays visible).
    #[must_use]
    pub fn provenance(&self, owner: &Owner) -> Option<&Provenance> {
        self.active.get(owner).map(|entry| &entry.provenance)
    }
}
