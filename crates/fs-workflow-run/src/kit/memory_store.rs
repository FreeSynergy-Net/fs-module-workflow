//! Pattern: Fake (Test Double) – an in-memory [`LayerStore`] over the identity the caller hands in.

use std::cell::RefCell;
use std::collections::BTreeMap;

use fs_interfaces::module::Context;
use fs_types::CheckedName;
use fs_workflow::WorkflowName;

use crate::{LayerStore, Stored, WorkflowRecord};

/// Pattern: Fake – records in memory, the identity of the link as given (never minted here).
pub struct MemoryStore {
    who: Context,
    records: RefCell<BTreeMap<String, WorkflowRecord>>,
}

impl MemoryStore {
    /// A store reached over the link of `who`. The caller brings the identity (a test mints it): the kit itself never mints a
    /// connection identity, so no build of it can claim a person.
    #[must_use]
    pub fn acting_as(who: Context) -> Self {
        Self {
            who,
            records: RefCell::default(),
        }
    }
}

impl LayerStore for MemoryStore {
    fn who(&self) -> &Context {
        &self.who
    }

    fn record<'a>(&'a self, name: &'a WorkflowName) -> Stored<'a, Option<WorkflowRecord>> {
        Box::pin(async move { Ok(self.records.borrow().get(name.as_str()).cloned()) })
    }

    fn keep<'a>(&'a self, name: &'a WorkflowName, record: WorkflowRecord) -> Stored<'a, ()> {
        Box::pin(async move {
            self.records
                .borrow_mut()
                .insert(name.as_str().to_owned(), record);
            Ok(())
        })
    }
}
