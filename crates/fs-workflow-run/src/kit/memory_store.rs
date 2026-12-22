//! Pattern: Fake (Test Double) – an in-memory [`LayerStore`] over the identity the caller hands in.

use std::cell::RefCell;
use std::collections::BTreeMap;

use fs_kernel_interfaces::module::Context;
use fs_kernel_types::CheckedName;
use fs_kernel_types::WorkflowName;

use crate::{LayerStore, Stored, WorkflowRecord, WriterRole};

/// Pattern: Fake – records in memory, the identity of the link as given (never minted here).
pub struct MemoryStore {
    who: Context,
    role: Option<Box<dyn WriterRole>>,
    records: RefCell<BTreeMap<String, WorkflowRecord>>,
}

impl MemoryStore {
    /// A store reached over the link of `who`. The caller brings the identity (a test mints it): the kit itself never mints a
    /// connection identity, so no build of it can claim a person.
    #[must_use]
    pub fn acting_as(who: Context) -> Self {
        Self {
            who,
            role: None,
            records: RefCell::default(),
        }
    }
}

impl MemoryStore {
    /// The same store, reached under `role` (an install identity, say) instead of the identity of the link. As the host would
    /// do: the receiving end stamps it, the caller never picks it.
    #[must_use]
    pub fn under(mut self, role: impl WriterRole + 'static) -> Self {
        self.role = Some(Box::new(role));
        self
    }
}

impl LayerStore for MemoryStore {
    fn who(&self) -> &Context {
        &self.who
    }

    fn writer(&self) -> &dyn WriterRole {
        match &self.role {
            Some(role) => role.as_ref(),
            None => &self.who,
        }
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
