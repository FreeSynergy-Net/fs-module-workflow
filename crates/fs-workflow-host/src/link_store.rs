//! Pattern: Adapter + Guard – the [`LayerStore`] a client link gets: the shelf of the host, written under the identity of the link.

use fs_interfaces::module::Context;
use fs_workflow::WorkflowName;
use fs_workflow_run::{LayerStore, Stored, WorkflowRecord};

use crate::RecordShelf;

/// Pattern: Adapter – a [`LayerStore`] over a [`RecordShelf`], reached over a client link. The role is the link's own identity
/// (`LayerStore::writer` default): a person writes both layers, a bot or an AI seat neither. There is NO constructor that takes a
/// role: the install role exists only inside the install path.
pub struct LinkStore<'a> {
    shelf: &'a dyn RecordShelf,
    who: Context,
}

impl<'a> LinkStore<'a> {
    /// The store for the link whose identity the receiving end stamped as `who`.
    #[must_use]
    pub fn over_link(shelf: &'a dyn RecordShelf, who: Context) -> Self {
        Self { shelf, who }
    }
}

impl LayerStore for LinkStore<'_> {
    fn who(&self) -> &Context {
        &self.who
    }

    fn record<'a>(&'a self, name: &'a WorkflowName) -> Stored<'a, Option<WorkflowRecord>> {
        self.shelf.get(name)
    }

    fn keep<'a>(&'a self, name: &'a WorkflowName, record: WorkflowRecord) -> Stored<'a, ()> {
        self.shelf.put(name, record)
    }
}
