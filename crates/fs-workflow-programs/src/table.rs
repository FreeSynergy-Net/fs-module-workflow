//! The table itself: active lists, staged lists, tombstones and the highest table generation applied.
//!
//! Pattern: Aggregate – one table that owns every list and answers each call whole, so no half write is ever visible.

use std::collections::{BTreeMap, BTreeSet};

use crate::answer::{Answer, Reason};
use crate::bounds::Bounds;
use fs_core_value::{CheckedName as _, ProgramName};

use crate::names::{Generation, Owner, Provenance, StageKey, TableGeneration};
use crate::table_sync::PendingSync;

#[derive(Debug, Clone)]
pub(crate) struct Staged {
    pub(crate) generation: Generation,
    pub(crate) key: StageKey,
    pub(crate) programs: BTreeSet<ProgramName>,
    pub(crate) since: u64,
    pub(crate) provenance: Provenance,
}

#[derive(Debug, Clone)]
pub(crate) struct Active {
    pub(crate) generation: Generation,
    pub(crate) key: Option<StageKey>,
    pub(crate) programs: BTreeSet<ProgramName>,
    pub(crate) provenance: Provenance,
}

/// The programs of the installed packages, as pushed by the package host.
#[derive(Debug, Clone, Default)]
pub struct ProgramTable {
    pub(crate) bounds: Bounds,
    pub(crate) active: BTreeMap<Owner, Active>,
    pub(crate) staged: BTreeMap<Owner, Staged>,
    pub(crate) tombstones: BTreeMap<Owner, Generation>,
    pub(crate) seen: Option<TableGeneration>,
    pub(crate) pending: Option<PendingSync>,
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
    pub(crate) fn held(&self, owner: &Owner) -> Option<Generation> {
        let active = self.active.get(owner).map(|entry| entry.generation);
        let removed = self.tombstones.get(owner).copied();
        active.max(removed)
    }

    pub(crate) fn read_programs(&self, names: &[String]) -> Result<BTreeSet<ProgramName>, Reason> {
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
