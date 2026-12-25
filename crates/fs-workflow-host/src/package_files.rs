//! Pattern: Facade over the two readers – the flow files directly in a package's own folder become shipped layers: the short TOML form
//! (`*.toml`, the file format of shipped flows) beside the Serverless Workflow form (`*.yaml`, foreign input). One owner per flow name
//! across both forms: a name brought by more than one file is refused for EVERY file that brings it, and each refusal names all of them.
//!
//! Only the install calls it, so the short form is read as the package host's (`Origin::PackageHost`: a file may name its program with
//! `for`). Reads files and writes nothing.

use std::path::Path;

use fs_kernel_types::CheckedName as _;
use fs_workflow_import_swf::{AliasTable, FILE_LIMIT_BYTES, FileReport};
use fs_workflow_run::{ShippedFiles, ShippedLayer, shipped_from_dir};
use fs_workflow_short::flow::Origin;
use fs_workflow_short::short_toml::read_flow;

/// One layer and the file it came from.
struct Read {
    file: String,
    layer: ShippedLayer,
}

/// The flow files directly in `dir` (`*.toml` and `*.yaml`; a folder below is not read) and the alias table, when given, as shipped
/// layers in file-name order. A file that is refused is named in the report and the rest goes on.
///
/// # Errors
/// The `std::io::Error` of reading the folder itself.
pub(crate) fn package_layers(dir: &Path, aliases: Option<&Path>) -> std::io::Result<ShippedFiles> {
    let yaml = shipped_from_dir(dir, None)?;
    let mut report = yaml.report;
    let mut read: Vec<Read> = report
        .per_file
        .iter()
        .map(|file| file.file.clone())
        .zip(yaml.layers)
        .map(|(file, layer)| Read { file, layer })
        .collect();
    let mut files: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .collect();
    files.sort();
    for path in files {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        report.files += 1;
        match short_layer(&path) {
            Ok(layer) => {
                report.imported += 1;
                report.steps += layer.workflow.steps().len();
                report.per_file.push(FileReport {
                    file: file.clone(),
                    steps: layer.workflow.steps().len(),
                    foreign: layer.workflow.foreign_count(),
                    left_out: Vec::new(),
                    swf_parsed: false,
                });
                read.push(Read { file, layer });
            }
            Err(why) => report.failed.push((file, why)),
        }
    }
    read.sort_by(|a, b| a.file.cmp(&b.file));
    let mut read = one_owner_per_name(read, &mut report.failed);
    report.imported = read.len();
    if let Some(tsv) = aliases {
        attach_aliases(tsv, &mut read, &mut report);
    }
    Ok(ShippedFiles {
        layers: read.into_iter().map(|r| r.layer).collect(),
        report,
    })
}

/// One short TOML file as a shipped layer, read as the package host's.
fn short_layer(path: &Path) -> Result<ShippedLayer, String> {
    let text = bounded(path)?;
    read_flow(&text, Origin::PackageHost)
        .and_then(|flow| flow.shipped_layer())
        .map_err(|why| why.to_string())
}

fn bounded(path: &Path) -> Result<String, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > FILE_LIMIT_BYTES {
        return Err("the file is larger than the limit of a flow file".to_owned());
    }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

/// Keeps a layer only when no other file brings its name; every refusal names all files of that name.
fn one_owner_per_name(read: Vec<Read>, failed: &mut Vec<(String, String)>) -> Vec<Read> {
    let owners: Vec<(String, String)> = read
        .iter()
        .map(|r| (r.layer.workflow.name().as_str().to_owned(), r.file.clone()))
        .collect();
    let mut kept = Vec::new();
    for each in read {
        let name = each.layer.workflow.name().as_str();
        let files: Vec<&str> = owners
            .iter()
            .filter(|(other, _)| other == name)
            .map(|(_, file)| file.as_str())
            .collect();
        if files.len() > 1 {
            let why = format!(
                "the flow name `{name}` is brought by more than one file ({}): refused for all of them",
                files.join(", ")
            );
            failed.push((each.file.clone(), why));
        } else {
            kept.push(each);
        }
    }
    kept
}

fn attach_aliases(
    tsv: &Path,
    read: &mut [Read],
    report: &mut fs_workflow_import_swf::ImportReport,
) {
    let table = match bounded(tsv) {
        Ok(text) => AliasTable::parse(&text),
        Err(why) => {
            let name = tsv.file_name().map_or_else(
                || "aliases".to_owned(),
                |n| n.to_string_lossy().into_owned(),
            );
            report.failed.push((name, why));
            return;
        }
    };
    report.aliases_unmatched += table.unreadable.len();
    for (old, new) in &table.rows {
        match read.iter_mut().find(|r| r.layer.workflow.name() == new) {
            Some(r) => {
                r.layer.workflow.aliases.push(old.clone());
                report.aliases += 1;
            }
            None => report.aliases_unmatched += 1,
        }
    }
}
