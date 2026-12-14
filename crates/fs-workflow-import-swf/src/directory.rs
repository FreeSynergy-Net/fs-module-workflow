//! Pattern: Facade – reads a folder of flows and the alias table into workflows and ONE [`ImportReport`]. The service calls it
//! at start (WO-4); it reads files and nothing else, and writes nothing.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::Path;

use fs_workflow::Workflow;

use crate::{AliasTable, ImportReport, Walker};

/// What a folder gave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// The workflows, in file-name order, aliases attached.
    pub workflows: Vec<Workflow>,
    /// Counts and lines.
    pub report: ImportReport,
}

/// Reads every `*.yaml` directly in `dir` (not below: `run/rules.yaml` is no flow and is only named in `report.skipped`) and
/// attaches the aliases of `aliases_tsv` when given. A file that is refused is listed in `report.failed`; the rest goes on.
///
/// # Errors
/// The `std::io::Error` of reading the folder itself.
pub fn import_dir(dir: &Path, aliases_tsv: Option<&Path>) -> std::io::Result<Imported> {
    let mut files: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    files.sort();
    let mut out = Imported::default();
    for path in &files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_dir() {
            out.report.skipped.extend(yaml_names(path, &name));
        } else if path.extension().is_some_and(|e| e == "yaml") {
            read_file(path, &name, &mut out);
        }
    }
    if let Some(tsv) = aliases_tsv {
        attach_aliases(&AliasTable::parse(&std::fs::read_to_string(tsv)?), &mut out);
    }
    tally(&mut out);
    Ok(out)
}

fn yaml_names(dir: &Path, prefix: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .filter_map(|p| {
            p.file_name()
                .map(|n| format!("{prefix}/{}", n.to_string_lossy()))
        })
        .collect();
    names.sort();
    names
}

/// The most bytes of ONE flow file the folder reader takes (a security floor: the real flows are below 100 KB). A larger file is
/// refused into `report.failed`; the bound is also what keeps the reader's alias expansion small (it scales with the input).
pub const FILE_LIMIT_BYTES: u64 = 4 * 1024 * 1024;

/// The text of `path`: a REGULAR file only (a link, a FIFO or a device is refused, never opened) and at most
/// [`FILE_LIMIT_BYTES`].
fn bounded_text(path: &Path) -> Result<String, String> {
    let kind = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !kind.is_file() {
        return Err("not a regular file (a link, pipe or device is not read)".to_owned());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("not a regular file (a link, pipe or device is not read)".to_owned());
    }
    let mut raw = Vec::new();
    file.take(FILE_LIMIT_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > FILE_LIMIT_BYTES {
        return Err(format!("too large (more than {FILE_LIMIT_BYTES} bytes)"));
    }
    String::from_utf8(raw).map_err(|e| e.to_string())
}

fn read_file(path: &Path, name: &str, out: &mut Imported) {
    out.report.files += 1;
    match bounded_text(path) {
        Err(e) => out.report.failed.push((name.to_owned(), e)),
        Ok(text) => match Walker.walk(&text, name) {
            Err(e) => out.report.failed.push((name.to_owned(), e.to_string())),
            Ok(walked) => {
                out.report.imported += 1;
                if !walked.report.swf_parsed {
                    out.report.swf_failed += 1;
                }
                out.report.per_file.push(walked.report);
                out.workflows.push(walked.workflow);
            }
        },
    }
}

fn attach_aliases(table: &AliasTable, out: &mut Imported) {
    out.report.aliases_unmatched += table.unreadable.len();
    for (old, new) in &table.rows {
        match out.workflows.iter_mut().find(|w| w.name() == new) {
            Some(w) => {
                w.aliases.push(old.clone());
                out.report.aliases += 1;
            }
            None => out.report.aliases_unmatched += 1,
        }
    }
}

fn tally(out: &mut Imported) {
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for w in &out.workflows {
        let parts = w
            .foreign
            .iter()
            .chain(w.steps().iter().flat_map(|s| s.foreign.iter()));
        for part in parts {
            *reasons.entry(part.reason().to_string()).or_default() += 1;
        }
        for s in w.steps() {
            let kind = s
                .kind_word
                .as_ref()
                .map_or("unknown".to_owned(), ToString::to_string);
            *kinds.entry(kind.clone()).or_default() += 1;
            if s.call.is_some() {
                out.report.calls_mapped += 1;
            } else if kind == "call" {
                out.report.calls_unmapped += 1;
            }
        }
        out.report.steps += w.steps().len();
    }
    out.report.steps_per_kind = kinds;
    out.report.foreign_per_reason = reasons;
}
