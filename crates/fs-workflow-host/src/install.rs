//! Pattern: Facade over the importer – the package install hook: the shipped layers of a package's own files, refreshed under the
//! install identity.
//!
//! Two conditions of the advisors live here: (a) the store that carries the install role is built INSIDE [`install_package`], is
//! private to this file and is never returned, stored or handed to a callback, so it cannot be reached over a client link; (b) the
//! shipped layers are read from the package's own folder by this function and from nowhere else (it takes no layers).

use std::path::{Path, PathBuf};

use fs_kernel_interfaces::module::{Context, ProgramName, Refusal, kinds};
use fs_kernel_types::WorkflowName;
use fs_workflow_import_swf::ImportReport;
use fs_workflow_run::{
    Imported, Importer, LayerStore, StoreImporter, Stored, WorkflowRecord, WriterRole,
};

use fs_object_host::{RecordShelf, ShippedShelf};

use crate::codec::shipped_fields;
use crate::package_files::package_layers;
use crate::shelf::{WorkflowShelf, kind, record_name};

/// Pattern: Value Object – the INSTALLED package as the install reads it: the folder of the workflow files it ships (the package
/// source dir the install hook was started for) and its OWN programs (from the checked package the host unpacked, never from a
/// file; a package that ships no program has none). Not a path or a program a client picks: the host's install hook makes it from
/// the package it unpacked. A shipped file may bind only one of these programs with `for`.
#[derive(Clone, Debug)]
pub struct PackageSource {
    dir: PathBuf,
    installing_programs: Vec<ProgramName>,
}

impl PackageSource {
    /// The own folder `dir` of the installed package whose own programs are `installing_programs` (empty: the package owns no program,
    /// so every `for` of its files is refused).
    #[must_use]
    pub fn installed_at(dir: impl Into<PathBuf>, installing_programs: Vec<ProgramName>) -> Self {
        Self {
            dir: dir.into(),
            installing_programs,
        }
    }

    fn dir(&self) -> &Path {
        &self.dir
    }
}

/// What an install did.
#[derive(Debug)]
pub struct Installed {
    /// Per shipped file: added, refreshed or unchanged.
    pub imported: Vec<Imported>,
    /// Counts and lines of the reading (what was refused stays named there).
    pub report: ImportReport,
}

/// The role of the package install: may refresh the SHIPPED layer, never writes the OWN layer. Private: nothing outside this file
/// can name it, so nothing outside can claim it.
struct InstallIdentity;

impl WriterRole for InstallIdentity {
    fn may_refresh_shipped(&self) -> Result<(), Refusal> {
        Ok(())
    }

    fn may_write_own(&self) -> Result<(), Refusal> {
        Err(Refusal::saying(
            &kinds::FORBIDDEN,
            "the install identity refreshes the shipped layer only, never the own layer of a person",
        ))
    }
}

/// The store of the install path: the SHIPPED layer of the shelf under the install role. Private and never returned; it is the only
/// holder of the [`ShippedShelf`] port in this crate.
struct InstallStore<'a> {
    shelf: &'a dyn RecordShelf,
    shipped: &'a dyn ShippedShelf,
    seat: Context,
}

impl LayerStore for InstallStore<'_> {
    fn who(&self) -> &Context {
        &self.seat
    }

    fn writer(&self) -> &dyn WriterRole {
        &InstallIdentity
    }

    fn record<'a>(&'a self, name: &'a WorkflowName) -> Stored<'a, Option<WorkflowRecord>> {
        Box::pin(async move { WorkflowShelf::over(self.shelf).get(name).await })
    }

    fn keep<'a>(&'a self, name: &'a WorkflowName, record: WorkflowRecord) -> Stored<'a, ()> {
        Box::pin(async move {
            let fields = shipped_fields(&record.parent)?;
            self.shipped
                .put_shipped(&kind(), &record_name(name)?, fields)
                .await
        })
    }
}

/// Imports the workflow files of `package` (the short TOML form `*.toml` and the Serverless Workflow form `*.yaml`, one owner per flow
/// name across both; a file whose `for` names no program of the package is refused and named in the report) as
/// shipped records: a new name is added, a changed file refreshes the shipped parent
/// only, an unchanged one stays; a person's own layer is never touched. `seat` is the host's own seat of the install hook (a label
/// for the store; the role is fixed inside and does not depend on it).
///
/// # Errors
/// `not-found`: the package folder cannot be read. `forbidden`: the shelf refused (cannot happen for the install role). The shelf's own refusals come through. A file that
/// does not read is named in [`Installed::report`] and the rest goes on.
#[allow(clippy::result_large_err)] // `Refusal` is the kernel's refusal value, as everywhere in the contract
pub async fn install_package<S: RecordShelf + ShippedShelf>(
    shelf: &S,
    seat: Context,
    package: &PackageSource,
    aliases: Option<&Path>,
) -> Result<Installed, Refusal> {
    let files = package_layers(package.dir(), &package.installing_programs, aliases)
        .map_err(|_| Refusal::saying(&kinds::NOT_FOUND, "the package folder cannot be read"))?;
    let store = InstallStore {
        shelf,
        shipped: shelf,
        seat,
    };
    let imported = StoreImporter::over(&store).import(&files.layers).await?;
    Ok(Installed {
        imported,
        report: files.report,
    })
}
