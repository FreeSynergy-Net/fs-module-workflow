//! Pattern: Port (Repository) – where the host keeps the layered workflow records, and the read side the runner uses over it.

use fs_workflow::{Workflow, WorkflowName};
use fs_workflow_run::{Reading, Stored, WorkflowRecord, WorkflowSource};

/// Pattern: Port – the records of kind `workflow` with BOTH layers (shipped parent, own layer), by name. This is what the host has
/// to offer in process; today it keeps flat field records only. No rights here: the callers ([`crate::LinkStore`], the install
/// path) ask the writer role before they `put`.
pub trait RecordShelf {
    /// The record of `name`, both layers.
    fn get<'a>(&'a self, name: &'a WorkflowName) -> Stored<'a, Option<WorkflowRecord>>;

    /// Keeps `record` under `name`.
    fn put<'a>(&'a self, name: &'a WorkflowName, record: WorkflowRecord) -> Stored<'a, ()>;

    /// The names of all records, in a stable order (what a list shows).
    fn names(&self) -> Stored<'_, Vec<WorkflowName>>;
}

/// Pattern: Adapter – a [`WorkflowSource`] straight over a shelf: own wins over shipped, read only, no identity involved.
pub struct ShelfSource<'a> {
    shelf: &'a dyn RecordShelf,
}

impl<'a> ShelfSource<'a> {
    /// A source over `shelf`.
    #[must_use]
    pub fn over(shelf: &'a dyn RecordShelf) -> Self {
        Self { shelf }
    }
}

impl WorkflowSource for ShelfSource<'_> {
    fn workflow<'a>(&'a self, name: &'a WorkflowName) -> Reading<'a, Option<Workflow>> {
        Box::pin(async move { Ok(self.shelf.get(name).await?.map(|record| record.resolve())) })
    }
}
