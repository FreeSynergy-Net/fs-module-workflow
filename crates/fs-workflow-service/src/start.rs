//! What the module tells the shell of every module service about its start.
//!
//! Pattern: Factory Method (`DoorStart::doors`) over the one [`door`]: the module behind the door of its owner, with the read
//! words of `workflow.list` and `workflow.get` answered by the door through the forms of the module (define once: no second read
//! path). The folder of the flow files is the shipped default or the word `--sources`.

#![allow(clippy::unused_async_trait_impl)] // the trait is async, reading the folder is not

use std::io;
use std::sync::Arc;

use fs_kernel_service_shell::{About, DoorStart, ModuleName, ModuleService};
use fs_rpc::handled::{Handled, ReadForms};
use fs_rpc::{Guarded, Ports, ServerIdentity, Start};
use fs_workflow_import_swf::ImportReport;

use crate::core::WorkflowCore;
use crate::library::{Library, Sources};
use crate::names::{FORM_RECORD, FORM_ROWS, KIND_OBJECT, PROGRAM};
use crate::owner::sample_owner;
use crate::sample::sample_library;

/// The workflow module as a service over the flow files of `sources`.
#[derive(Clone, Debug)]
pub struct WorkflowModule {
    sources: Sources,
}

impl WorkflowModule {
    /// The module over `sources`.
    #[must_use]
    pub fn new(sources: Sources) -> Self {
        Self { sources }
    }

    /// The module over the shipped default folder.
    #[must_use]
    pub fn shipped() -> Self {
        Self::new(Sources::shipped())
    }

    /// The folder it reads.
    #[must_use]
    pub fn sources(&self) -> &Sources {
        &self.sources
    }
}

/// The line the service says once it has read its files: the counts of the report.
#[must_use]
pub fn started_line(report: &ImportReport) -> String {
    format!(
        "fs-workflow-service: read {} files, {} workflows, {} steps, {} parts without an object, {} refused",
        report.files,
        report.imported,
        report.steps,
        report.foreign_total(),
        report.failed.len()
    )
}

impl ModuleService for WorkflowModule {
    fn module(&self) -> ModuleName {
        ModuleName::new(PROGRAM)
    }

    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-workflow-service", env!("CARGO_PKG_VERSION"))
    }

    fn about(&self) -> About {
        About(
            "Serves the workflows and their steps (read only), read from the flow files at start.\n--sources DIR  the folder of the flow files (default: the shipped data folder, data/default-sources.txt).\n--sample serves three small flows of the package instead.",
        )
    }
}

/// The forms the read words answer from: the list (`workflow.list`) and the one workflow (`workflow.get`). No search leaf: the
/// module declares no `workflow.search`.
#[must_use]
pub fn read_forms() -> ReadForms {
    ReadForms::new(FORM_ROWS, FORM_RECORD)
}

/// The module `core` behind the door of `ports`, with the reads of the workflows answered by the door.
///
/// # Errors
/// The declared commands and the handlers disagree (a test holds them equal).
pub fn door(core: WorkflowCore, ports: Ports) -> io::Result<Guarded<Handled<WorkflowCore>>> {
    let core =
        Handled::new(core).map_err(|refused| io::Error::other(refused.detail().to_owned()))?;
    Ok(Guarded::new(core, ports).readable(KIND_OBJECT, &read_forms()))
}

impl DoorStart for WorkflowModule {
    type Doors = Guarded<Handled<WorkflowCore>>;

    fn sample_doors(&self) -> io::Result<Self::Doors> {
        let library = sample_library()?;
        eprintln!("{}", started_line(library.report()));
        let me = sample_owner();
        door(
            WorkflowCore::new(Arc::new(library), me.clone()),
            Ports::installation_owner(me),
        )
    }

    async fn doors(&self, start: &Start) -> io::Result<Self::Doors> {
        let ports = start.ports()?;
        let me = start.owner().cloned().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "a module of parts needs its owner")
        })?;
        let library = Library::load_or_empty(&self.sources)?;
        if library.workflows().is_empty() {
            eprintln!(
                "fs-workflow-service: no flow files at {}: serving an empty list (name a folder with --sources)",
                self.sources.dir().display()
            );
        }
        eprintln!("{}", started_line(library.report()));
        door(WorkflowCore::new(Arc::new(library), me), ports)
    }
}
