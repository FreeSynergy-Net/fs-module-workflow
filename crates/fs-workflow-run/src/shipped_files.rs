//! Pattern: Adapter (files to shipped layers) – reads a folder of Serverless Workflow files with the format package (nested `do`
//! bodies flat, deterministic ids) and gives the SHIPPED layers the importer stores. Reads files and writes nothing.
//!
//! The folder is the caller's: the service passes the folder of the module's default sources (`data/default-sources.txt` of
//! `fs-workflow-service`, below the system share place) or the one a person named; this crate keeps no path of its own.

use std::path::Path;

use fs_kernel_types::{BasicValue as _, CheckedName as _};
use fs_workflow::Workflow;
use fs_workflow_import_swf::{ImportReport, import_dir_flat};
use serde_norway::Value as Yaml;

use crate::{ShippedLayer, ShippedVersion};

/// What a folder gave: the shipped layers in file-name order and the report of the reading (what was refused stays named there).
#[derive(Debug, Default)]
pub struct ShippedFiles {
    /// The shipped layers.
    pub layers: Vec<ShippedLayer>,
    /// Counts and lines of the reading.
    pub report: ImportReport,
}

/// The version the file says (`document.version`), when it says one that reads.
fn version_of(workflow: &Workflow) -> Option<ShippedVersion> {
    workflow.foreign.iter().find_map(|part| {
        let top: Yaml = serde_norway::from_str(&part.source().canonical()).ok()?;
        let text = top.get("document")?.get("version")?.as_str()?.to_owned();
        ShippedVersion::parse(&text).ok()
    })
}

/// Reads the flow files directly in `dir` (and the alias table, when given) into shipped layers.
///
/// # Errors
/// The `std::io::Error` of reading the folder itself; a file that is refused is named in the report and the rest goes on.
pub fn shipped_from_dir(dir: &Path, aliases: Option<&Path>) -> std::io::Result<ShippedFiles> {
    let read = import_dir_flat(dir, aliases)?;
    let layers = read
        .workflows
        .into_iter()
        .map(|workflow| ShippedLayer {
            version: version_of(&workflow),
            workflow,
        })
        .collect();
    Ok(ShippedFiles {
        layers,
        report: read.report,
    })
}
