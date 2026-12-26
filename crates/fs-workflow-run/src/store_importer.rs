//! Pattern: Template Method over the profile shape – the importer body: refuse a writer that may not refresh, then per shipped layer add, refresh the
//! parent only, or leave alone; the own layer is carried over untouched.

use crate::{Imported, Importer, Importing, LayerStore, ShippedLayer, WorkflowRecord};

/// Pattern: Template Method – the [`Importer`] over a [`LayerStore`]. Started by a person or by the package install: the identity
/// of the store's link is asked FIRST (`WriterRole::may_refresh_shipped`: a person or the install identity); a run, a bot or an AI seat gets a refusal and nothing is read or kept.
pub struct StoreImporter<'a> {
    store: &'a dyn LayerStore,
}

impl<'a> StoreImporter<'a> {
    /// An importer over `store`.
    #[must_use]
    pub fn over(store: &'a dyn LayerStore) -> Self {
        Self { store }
    }
}

impl Importer for StoreImporter<'_> {
    fn import<'a>(&'a self, layers: &'a [ShippedLayer]) -> Importing<'a> {
        Box::pin(async move {
            self.store.writer().may_refresh_shipped()?;
            // `for` binds a workflow to a program: checked for EVERY layer before anything is kept, so a refusal changes nothing.
            if layers.iter().any(|layer| {
                fs_workflow::PlanBinding::of(&layer.workflow)
                    .program
                    .is_some()
            }) {
                self.store.writer().may_bind_program()?;
            }
            let mut done = Vec::with_capacity(layers.len());
            for layer in layers {
                let name = layer.workflow.name();
                let said = match self.store.record(name).await? {
                    None => {
                        self.store
                            .keep(name, WorkflowRecord::shipped(layer.clone()))
                            .await?;
                        Imported::Added(name.clone())
                    }
                    Some(have) if have.parent == *layer => Imported::Unchanged(name.clone()),
                    Some(mut have) => {
                        have.parent = layer.clone();
                        self.store.keep(name, have).await?;
                        Imported::Refreshed(name.clone())
                    }
                };
                done.push(said);
            }
            Ok(done)
        })
    }
}
