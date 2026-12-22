//! Pattern: Adapter + Guard – the [`LayerStore`] a client link gets: the OWN layer of the host's shelf, written under the identity of the link.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::Context;
use fs_object_host::{RecordShelf, ShelfFuture};
use fs_kernel_types::WorkflowName;
use fs_workflow_run::{LayerStore, Stored, WorkflowRecord};

use crate::codec::own_fields;
use crate::shelf::{WorkflowShelf, kind, record_name};

/// Pattern: Adapter – a [`LayerStore`] over a [`RecordShelf`], reached over a client link. The role is the link's own identity
/// (`LayerStore::writer` default): a person writes both layers, a bot or an AI seat neither. It holds the read-and-own port only
/// (no `ShippedShelf`), so by its type it cannot write the shipped layer; there is NO constructor that takes a role.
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
        Box::pin(async move { WorkflowShelf::over(self.shelf).get(name).await })
    }

    fn keep<'a>(&'a self, name: &'a WorkflowName, record: WorkflowRecord) -> Stored<'a, ()> {
        let put: ShelfFuture<'a, ()> = match record_name(name) {
            Ok(host_name) => {
                let fields = own_fields(&record.own);
                Box::pin(async move { self.shelf.put_own(&kind(), &host_name, fields).await })
            }
            Err(refusal) => Box::pin(async move { Err(refusal) }),
        };
        put
    }
}
