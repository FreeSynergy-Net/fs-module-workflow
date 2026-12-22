//! Pattern: Adapter (Port to Port) – the read side the runner uses over the layered store: own wins over shipped, resolved once per read.

use fs_kernel_types::WorkflowName;
use fs_workflow::Workflow;

use crate::{LayerStore, Reading, WorkflowSource};

/// Pattern: Adapter – a [`WorkflowSource`] over a [`LayerStore`]; it reads, it never writes.
pub struct ResolvedSource<'a> {
    store: &'a dyn LayerStore,
}

impl<'a> ResolvedSource<'a> {
    /// A source over `store`.
    #[must_use]
    pub fn over(store: &'a dyn LayerStore) -> Self {
        Self { store }
    }
}

impl WorkflowSource for ResolvedSource<'_> {
    fn workflow<'a>(&'a self, name: &'a WorkflowName) -> Reading<'a, Option<Workflow>> {
        Box::pin(async move {
            Ok(self
                .store
                .record(name)
                .await?
                .map(|record| record.resolve()))
        })
    }
}
