//! Pattern: Port (write side of a Repository) – where the layered workflow records live (the store of the host), and the ONE way a
//! person's own layer is written.
//!
//! Rights stay in the door: the port takes the caller's identity from the link ([`LayerStore::who`], stamped by the receiving end,
//! never an argument) and EVERY write asks `refuse_profile_write` first, so a run, a bot or an AI seat is refused before anything
//! changes. A run never writes a profile; the importer is started by a person or by the package install only.

use std::future::Future;
use std::pin::Pin;

use fs_interfaces::module::{Context, Refusal};
use fs_interfaces::object::refuse_profile_write;
use fs_workflow::WorkflowName;

use crate::{OwnLayer, WorkflowRecord};

/// What a store call brings: a boxed local future.
pub type Stored<'a, T> = Pin<Box<dyn Future<Output = Result<T, Refusal>> + 'a>>;

/// Pattern: Port – the records of the workflows, with both layers.
pub trait LayerStore {
    /// The identity of the link this store was reached over (stamped by the receiving end).
    fn who(&self) -> &Context;

    /// The record of `name`, both layers.
    fn record<'a>(&'a self, name: &'a WorkflowName) -> Stored<'a, Option<WorkflowRecord>>;

    /// Keeps `record` under `name` (the caller has asked [`refuse_profile_write`] before).
    fn keep<'a>(&'a self, name: &'a WorkflowName, record: WorkflowRecord) -> Stored<'a, ()>;
}

/// Pattern: Guard (Protection Proxy) – the one way the OWN layer is written: by a person, never by a run.
pub struct OwnLayerWriter<'a> {
    store: &'a dyn LayerStore,
}

impl<'a> OwnLayerWriter<'a> {
    /// A writer over `store`.
    #[must_use]
    pub fn over(store: &'a dyn LayerStore) -> Self {
        Self { store }
    }

    /// Sets the own layer of `name` (an empty layer is the same as [`Self::clear`]: back to shipped).
    ///
    /// # Errors
    /// `forbidden` when the link is not a person in person; `not-found` when there is no shipped record of that name.
    #[allow(clippy::result_large_err)] // `Refusal` is the kernel's refusal value, as everywhere in the contract
    pub async fn set(&self, name: &WorkflowName, own: OwnLayer) -> Result<(), Refusal> {
        refuse_profile_write(self.store.who())?;
        let Some(mut record) = self.store.record(name).await? else {
            return Err(Refusal::saying(
                &fs_interfaces::module::kinds::NOT_FOUND,
                "no such workflow",
            ));
        };
        record.own = own;
        self.store.keep(name, record).await
    }

    /// Empties the own layer of `name`: the shipped workflow shows again.
    ///
    /// # Errors
    /// As [`Self::set`].
    #[allow(clippy::result_large_err)] // as `set`
    pub async fn clear(&self, name: &WorkflowName) -> Result<(), Refusal> {
        self.set(name, OwnLayer::empty()).await
    }
}
