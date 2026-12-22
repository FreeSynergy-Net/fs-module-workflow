//! Pattern: Facade – reads a folder of flows and the alias table into workflows and ONE [`ImportReport`]. The service calls it
//! at start (WO-4); it reads files and nothing else, and writes nothing.

use std::collections::BTreeMap;
use std::path::Path;

use fs_workflow::Workflow;

use crate::bounded::bounded_text;
use crate::{AliasTable, ImportReport, Walker};

/// What a folder gave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// The workflows, in file-name order, aliases attached.
    pub workflows: Vec<Workflow>,
    /// Counts and lines.
    pub report: ImportReport,
}

/// Reads every `*.yaml` directly in `dir` (not below: a subfolder is only named in `report.skipped`; the shipped place is read by [`import_shipped`]) and
/// attaches the aliases of `aliases_tsv` when given. A file that is refused is listed in `report.failed`; the rest goes on.
///
/// # Errors
/// The `std::io::Error` of reading the folder itself.
pub fn import_dir(dir: &Path, aliases_tsv: Option<&Path>) -> std::io::Result<Imported> {
    import_dir_in(dir, aliases_tsv, Reading::flat_folder())
}

/// The SHIPPED folder of the system: the flow files directly in `dir` AND those in its direct subfolders (one folder per package that
/// ships flows, `dir/<module>/*.yaml`, plain files only, a link is never followed). One owner per flow name: a second file that brings
/// a name already read is refused into `report.failed` naming both files.
///
/// # Errors
/// The `std::io::Error` of reading the folder itself.
pub fn import_shipped(dir: &Path, aliases_tsv: Option<&Path>) -> std::io::Result<Imported> {
    import_dir_in(dir, aliases_tsv, Reading::shipped_folder())
}

/// [`import_dir`] with nested `do` bodies made flat steps (deterministic ids, see [`crate::flatten`]): the reading the runner's
/// importer uses.
///
/// # Errors
/// The `std::io::Error` of reading the folder itself.
pub fn import_dir_flat(dir: &Path, aliases_tsv: Option<&Path>) -> std::io::Result<Imported> {
    import_dir_in(
        dir,
        aliases_tsv,
        Reading {
            flat: true,
            ..Reading::flat_folder()
        },
    )
}

/// How a folder is read.
#[derive(Clone, Copy)]
struct Reading {
    /// Nested `do` bodies become flat steps.
    flat: bool,
    /// Direct subfolders hold flows too, and a flow name has one owner.
    below: bool,
}

impl Reading {
    fn flat_folder() -> Self {
        Self {
            flat: false,
            below: false,
        }
    }

    fn shipped_folder() -> Self {
        Self {
            flat: false,
            below: true,
        }
    }
}

fn import_dir_in(
    dir: &Path,
    aliases_tsv: Option<&Path>,
    reading: Reading,
) -> std::io::Result<Imported> {
    let flat = reading.flat;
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
        let is_link = path
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink());
        if reading.below && is_link {
            // a link is never followed (it could pull a file of another place into the list)
            out.report
                .failed
                .push((name, "a link is not read".to_owned()));
        } else if path.is_dir() && reading.below {
            read_package_folder(path, &name, &mut out, flat);
        } else if path.is_dir() {
            out.report.skipped.extend(yaml_names(path, &name));
        } else if path.extension().is_some_and(|e| e == "yaml") {
            read_file(path, &name, &mut out, flat);
        }
    }
    if reading.below {
        refuse_shared_names(&mut out);
    }
    if let Some(tsv) = aliases_tsv {
        match bounded_text(tsv) {
            Ok(text) => attach_aliases(&AliasTable::parse(&text), &mut out),
            Err(why) => {
                let name = tsv.file_name().map_or_else(
                    || "aliases".to_owned(),
                    |n| n.to_string_lossy().into_owned(),
                );
                out.report.failed.push((name, why));
            }
        }
    }
    tally(&mut out);
    Ok(out)
}

/// One owner per flow name, and ORDER decides nothing: a name that more than one file brings is refused for EVERY file that brings it,
/// and each refusal names all of them (a package folder that sorts early cannot capture the name of another package).
fn refuse_shared_names(out: &mut Imported) {
    let names: Vec<String> = out.workflows.iter().map(|w| w.name().to_string()).collect();
    let files: Vec<String> = out.report.per_file.iter().map(|f| f.file.clone()).collect();
    let mut drop = vec![false; names.len()];
    for (i, name) in names.iter().enumerate() {
        let same: Vec<usize> = (0..names.len()).filter(|&j| names[j] == *name).collect();
        if same.len() > 1 {
            let all: Vec<&str> = same
                .iter()
                .filter_map(|&j| files.get(j).map(String::as_str))
                .collect();
            drop[i] = true;
            let why = format!(
                "the flow name `{name}` is brought by more than one file ({}): refused for all of them",
                all.join(", ")
            );
            out.report
                .failed
                .push((files.get(i).cloned().unwrap_or_default(), why));
        }
    }
    let mut keep = drop.iter().map(|d| !d);
    out.workflows.retain(|_| keep.next().unwrap_or(true));
    let mut keep = drop.iter().map(|d| !d);
    out.report.per_file.retain(|_| keep.next().unwrap_or(true));
    let removed = drop.iter().filter(|d| **d).count();
    out.report.imported = out.report.imported.saturating_sub(removed);
}

/// One folder of the shipped place (`<module>/*.yaml`): its plain files are flows; a folder or a link inside is not read.
fn read_package_folder(dir: &Path, prefix: &str, out: &mut Imported, flat: bool) {
    let listing = match std::fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(e) => {
            // a package folder that cannot be read is a failed line, never silently empty
            out.report.failed.push((prefix.to_owned(), e.to_string()));
            return;
        }
    };
    let mut files: Vec<_> = listing.filter_map(Result::ok).map(|e| e.path()).collect();
    files.sort();
    for path in files {
        let name = format!(
            "{prefix}/{}",
            path.file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default()
        );
        let plain = path.symlink_metadata().is_ok_and(|m| m.is_file());
        if !plain {
            out.report.failed.push((
                name,
                "only plain files are read below the folder".to_owned(),
            ));
        } else if path.extension().is_some_and(|e| e == "yaml") {
            read_file(&path, &name, out, flat);
        }
    }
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

fn read_file(path: &Path, name: &str, out: &mut Imported, flat: bool) {
    out.report.files += 1;
    match bounded_text(path) {
        Err(e) => out.report.failed.push((name.to_owned(), e)),
        Ok(text) => match if flat {
            Walker.walk_flat(&text, name)
        } else {
            Walker.walk(&text, name)
        } {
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
