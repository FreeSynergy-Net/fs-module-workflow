//! Pattern: Adapter – the generic ports of the host (`RecordShelf`, `ShippedShelf` of `fs-object-host`, over `Fields`) seen as the
//! workflow records of this module; and the read side the runner uses over them.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::KindName;
use fs_object_host::{RecordName, RecordShelf};
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::WorkflowName;
use fs_workflow::Workflow;
use fs_workflow_run::{Reading, WorkflowRecord, WorkflowSource};

use crate::codec::record_of;

/// The kind of the records this module keeps (the object of the kind sheet).
pub(crate) fn kind() -> KindName {
    KindName::parse("Workflow").expect("a fixed, valid kind name")
}

/// A workflow name as the host's record name.
pub(crate) fn record_name(name: &WorkflowName) -> Result<RecordName, Refusal> {
    RecordName::parse(name.as_str())
}

/// Pattern: Adapter – the records of kind `workflow` by [`WorkflowName`], read through the host's shelf port.
pub struct WorkflowShelf<'a> {
    shelf: &'a dyn RecordShelf,
}

impl<'a> WorkflowShelf<'a> {
    /// The workflow records on `shelf`.
    #[must_use]
    pub fn over(shelf: &'a dyn RecordShelf) -> Self {
        Self { shelf }
    }

    /// The record of `name` (both layers); `None` when nothing is shipped under it.
    ///
    /// # Errors
    /// The shelf's refusal, or `bad-arguments` for a stored value that does not read back.
    pub async fn get(&self, name: &WorkflowName) -> Result<Option<WorkflowRecord>, Refusal> {
        let host_name = record_name(name)?;
        match self.shelf.get(&kind(), &host_name).await? {
            Some(layered) => record_of(name, &layered),
            None => Ok(None),
        }
    }

    /// The names of all records, in the host's stable order (names that are no workflow name are left out).
    ///
    /// # Errors
    /// The shelf's refusal.
    pub async fn names(&self) -> Result<Vec<WorkflowName>, Refusal> {
        let listed = self.shelf.names(&kind()).await?;
        Ok(listed
            .iter()
            .filter_map(|n| WorkflowName::parse(n.as_str()).ok())
            .collect())
    }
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
        Box::pin(async move {
            let record = WorkflowShelf::over(self.shelf).get(name).await?;
            Ok(record.map(|r| r.resolve()))
        })
    }
}
