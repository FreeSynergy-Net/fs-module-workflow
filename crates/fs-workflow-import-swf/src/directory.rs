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
    import_dir_in(dir, aliases_tsv, false)
}

/// [`import_dir`] with nested `do` bodies made flat steps (deterministic ids, see [`crate::flatten`]): the reading the runner's
/// importer uses.
///
/// # Errors
/// The `std::io::Error` of reading the folder itself.
pub fn import_dir_flat(dir: &Path, aliases_tsv: Option<&Path>) -> std::io::Result<Imported> {
    import_dir_in(dir, aliases_tsv, true)
}

fn import_dir_in(dir: &Path, aliases_tsv: Option<&Path>, flat: bool) -> std::io::Result<Imported> {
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
            read_file(path, &name, &mut out, flat);
        }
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
    let file = open_plain(path)?;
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

/// Opens `path` for reading. On Unix with `O_NOFOLLOW | O_NONBLOCK`: a link swapped in after the metadata check is refused and a
/// FIFO swapped in cannot block the open itself; the handle check that follows then refuses it.
#[cfg(unix)]
fn open_plain(path: &Path) -> Result<std::fs::File, String> {
    use std::os::unix::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| e.to_string())
}

/// Opens `path` for reading (the link check before it is `symlink_metadata`).
#[cfg(not(unix))]
fn open_plain(path: &Path) -> Result<std::fs::File, String> {
    std::fs::File::open(path).map_err(|e| e.to_string())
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Red proof (T2): a FIFO where a file was does NOT block the open (without `O_NONBLOCK` a FIFO with no writer blocks it
    /// forever); the open returns and the handle check refuses it. A timeout makes a regression fail instead of hang.
    #[test]
    fn a_pipe_does_not_block_the_open() {
        let dir = tempfile::tempdir().unwrap();
        let pipe = dir.path().join("pipe.yaml");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .is_ok_and(|s| s.success());
        if !made {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let opened = open_plain(&pipe).and_then(|f| f.metadata().map_err(|e| e.to_string()));
            let _ = tx.send(opened.map(|m| m.is_file()));
        });
        let got = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the open of a pipe must return promptly");
        assert_eq!(got, Ok(false), "the pipe is opened but is no regular file");
    }
}
