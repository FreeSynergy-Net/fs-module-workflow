//! Pattern: Value Object (cut D7: never dropped silently) – what one import did, in counts and lines.

use std::collections::BTreeMap;
use std::fmt;

/// What one file gave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileReport {
    /// The file name.
    pub file: String,
    /// Steps read (top-level tasks of `do`).
    pub steps: usize,
    /// Foreign parts of the workflow and of its steps.
    pub foreign: usize,
    /// Lines that say what `swf-core` rejected or dropped, and comments that were not kept.
    pub left_out: Vec<String>,
    /// `swf-core` read the file as a whole.
    pub swf_parsed: bool,
}

/// What a whole import gave: counts, and one [`FileReport`] per file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Files looked at (the `*.yaml` of the folder).
    pub files: usize,
    /// Files that became a workflow.
    pub imported: usize,
    /// Files refused, with why: `(file, reason)`.
    pub failed: Vec<(String, String)>,
    /// Files `swf-core` could not read as a whole.
    pub swf_failed: usize,
    /// Steps over all files.
    pub steps: usize,
    /// Steps per task word (`call`, `switch` ...); `unknown` for a task without a known word.
    pub steps_per_kind: BTreeMap<String, usize>,
    /// Foreign parts per reason.
    pub foreign_per_reason: BTreeMap<String, usize>,
    /// Calls that read as `function:version@namespace`.
    pub calls_mapped: usize,
    /// Calls that do not.
    pub calls_unmapped: usize,
    /// Aliases attached to a workflow.
    pub aliases: usize,
    /// Alias rows whose new name is no workflow of this import, or lines of the table that are no row.
    pub aliases_unmatched: usize,
    /// YAML files one folder below that are not flows (`run/rules.yaml`): skipped, named here.
    pub skipped: Vec<String>,
    /// Per file.
    pub per_file: Vec<FileReport>,
}

impl ImportReport {
    /// All left-out lines over all files.
    #[must_use]
    pub fn left_out_total(&self) -> usize {
        self.per_file.iter().map(|f| f.left_out.len()).sum()
    }

    /// All foreign parts over all files.
    #[must_use]
    pub fn foreign_total(&self) -> usize {
        self.foreign_per_reason.values().sum()
    }
}

impl fmt::Display for ImportReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "files {}, imported {}, refused {}, swf-core could not read {}, steps {}, foreign {}, left_out {}, calls {}/{} (mapped/unmapped), aliases {} (+{} unmatched)",
            self.files,
            self.imported,
            self.failed.len(),
            self.swf_failed,
            self.steps,
            self.foreign_total(),
            self.left_out_total(),
            self.calls_mapped,
            self.calls_unmapped,
            self.aliases,
            self.aliases_unmatched
        )?;
        writeln!(f, "steps per kind: {:?}", self.steps_per_kind)?;
        writeln!(f, "foreign per reason: {:?}", self.foreign_per_reason)?;
        writeln!(f, "skipped (not flows): {:?}", self.skipped)?;
        for (file, why) in &self.failed {
            writeln!(f, "REFUSED {file}: {why}")?;
        }
        for file in self.per_file.iter().filter(|r| !r.swf_parsed) {
            writeln!(f, "swf-core cannot read {}", file.file)?;
        }
        Ok(())
    }
}
