//! Pattern: Adapter – the generic ports of the host (`RecordShelf`, `ShippedShelf` of `fs-object-host`, over `Fields`) seen as the
//! workflow records of this module; and the read side the runner uses over them.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::WorkflowName;
use fs_object_host::{Layer, RecordName, RecordShelf};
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

impl WorkflowShelf<'_> {
    /// The names of the ORPHANS: records the person still has an own layer of, whose shipped layer is gone (an uninstall or a package
    /// update dropped it). They are listed here, never lost: `get` answers `None` for them (nothing to run), this list and
    /// [`WorkflowShelf::discard_orphan`] are how they are shown and let go. They come back to life by the install of the package that
    /// ships the name again (the own layer then lies on the new shipped layer).
    ///
    /// # Errors
    /// The shelf's refusal.
    pub async fn orphans(&self) -> Result<Vec<WorkflowName>, Refusal> {
        let mut found = Vec::new();
        for name in self.names().await? {
            if self.is_orphan(&name).await? {
                found.push(name);
            }
        }
        Ok(found)
    }

    /// Lets go of the own layer of an orphan (the person deleted it): the own layer is emptied and the record no longer counts as an orphan
    /// (proven on the fake shelf; against the real host shelf it is a card).
    ///
    /// # Errors
    /// `unknown-record` (`not-an-orphan`): the record does not exist, or still has a shipped layer (its own layer is edited and
    /// reset by the ordinary words, never dropped here); the shelf's refusal.
    pub async fn discard_orphan(&self, name: &WorkflowName) -> Result<(), Refusal> {
        if !self.is_orphan(name).await? {
            return Err(Refusal::saying(&kinds::UNKNOWN_RECORD, "not-an-orphan"));
        }
        self.shelf
            .put_own(&kind(), &record_name(name)?, fs_record_words::Fields::new())
            .await
    }

    async fn is_orphan(&self, name: &WorkflowName) -> Result<bool, Refusal> {
        Ok(self
            .shelf
            .get(&kind(), &record_name(name)?)
            .await?
            .is_some_and(|layered| {
                layered.layer(Layer::Shipped).is_empty() && !layered.layer(Layer::Own).is_empty()
            }))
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
