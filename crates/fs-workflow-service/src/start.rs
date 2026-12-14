//! What the module tells the shell of every module service about its start.
//!
//! Pattern: Template Method hooks (`ServiceStart`): the shell puts the module behind the one door of its owner. The folder of the flow files is the shipped default or the word `--sources`.

#![allow(clippy::unused_async_trait_impl)] // the trait is async, reading the folder is not

use std::io;
use std::sync::Arc;

use fs_kernel_service_shell::{About, DataDir, ModuleName, ModuleService, ServiceStart};
use fs_rpc::ServerIdentity;
use fs_types::PersonRef;
use fs_workflow_import_swf::ImportReport;

use crate::core::WorkflowCore;
use crate::library::{Library, Sources};
use crate::names::PROGRAM;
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

impl ServiceStart for WorkflowModule {
    type Parts = WorkflowCore;

    fn sample(&self) -> io::Result<(Self::Parts, PersonRef)> {
        let library = sample_library()?;
        eprintln!("{}", started_line(library.report()));
        let me = sample_owner();
        Ok((WorkflowCore::new(Arc::new(library), me.clone()), me))
    }

    async fn open(&self, _data: &DataDir, me: &PersonRef) -> io::Result<Self::Parts> {
        let library = Library::load_or_empty(&self.sources)?;
        if library.workflows().is_empty() {
            eprintln!(
                "fs-workflow-service: no flow files at {}: serving an empty list (name a folder with --sources)",
                self.sources.dir().display()
            );
        }
        eprintln!("{}", started_line(library.report()));
        Ok(WorkflowCore::new(Arc::new(library), me.clone()))
    }
}
