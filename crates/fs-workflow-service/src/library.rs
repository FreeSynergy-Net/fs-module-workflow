//! What the service holds: the workflows read from the flow files at its start, and the report of that reading.
//!
//! Pattern: Repository (read only, in memory) over the Facade `import_dir` of the format package. The folder is DATA: the
//! shipped default is `data/default-sources.txt`, a folder below the system share place (the one place table of `fs-trusted-path`:
//! Unix `/usr/share/freesynergy`, Windows `<ProgramFiles>\FreeSynergy`); `--sources` is the outer-edge dev word. Nothing is written back.

use std::io;
use std::path::{Path, PathBuf};

use fs_kernel_types::CheckedName as _;
use fs_workflow::Workflow;
use fs_workflow_import_swf::{FileReport, ImportReport, import_dir, import_shipped};

/// The default folder, shipped as data: its name below the system share place (a package puts the flow files there).
const DEFAULT: &str = include_str!("../data/default-sources.txt");
/// The alias table that sits beside the flows (`<fs-tool-release>/data/`) or inside the folder.
const ALIASES: &str = "workflow-aliases.tsv";

/// Pattern: Value Object - the folder the flow files are read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sources {
    dir: PathBuf,
    named: bool,
}

impl Sources {
    /// The folder `dir`.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            named: true,
        }
    }

    /// The shipped default folder, below the system share place of this system. Where the system tells no place (Windows without
    /// a shell answer) the folder is empty, never one relative to the working folder: the list is empty and the service says so.
    #[must_use]
    pub fn shipped() -> Self {
        Self::shipped_in(fs_trusted_path::system_share_dir())
    }

    /// [`Self::shipped`] for a given share place (the tests run the Windows form under Linux, too).
    pub(crate) fn shipped_in(share: Option<PathBuf>) -> Self {
        Self {
            dir: share.map(|s| s.join(DEFAULT.trim())).unwrap_or_default(),
            named: false,
        }
    }

    /// The folder.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The alias table of the old workflow names: inside the folder, else in `../data/` beside it; `None` if there is none.
    fn aliases(&self) -> Option<PathBuf> {
        let inside = self.dir.join(ALIASES);
        let beside = self.dir.join("..").join("data").join(ALIASES);
        [inside, beside].into_iter().find(|p| p.is_file())
    }
}

/// The workflows in file order and what the reading did.
#[derive(Debug, Default)]
pub struct Library {
    workflows: Vec<Workflow>,
    report: ImportReport,
}

impl Library {
    /// Read the folder of `sources`.
    ///
    /// # Errors
    /// The folder cannot be read.
    pub fn load(sources: &Sources) -> io::Result<Self> {
        let aliases = sources.aliases();
        // the SHIPPED place holds one folder per package that ships flows; a folder the caller named is read flat
        let got = if sources.named {
            import_dir(sources.dir(), aliases.as_deref())?
        } else {
            import_shipped(sources.dir(), aliases.as_deref())?
        };
        Ok(Self {
            workflows: got.workflows,
            report: got.report,
        })
    }

    /// Add one workflow read from one file (the sample is made this way), with the report of that file.
    pub(crate) fn add(&mut self, workflow: Workflow, file: FileReport) {
        self.report.files += 1;
        self.report.imported += 1;
        self.report.steps += workflow.steps().len();
        self.report.per_file.push(file);
        self.workflows.push(workflow);
    }

    /// [`Self::load`], except that the SHIPPED default folder may be missing (an installation without flow files): then the library
    /// is empty and the caller says so. A folder the caller NAMED that is missing is an error.
    ///
    /// # Errors
    /// The folder cannot be read (a missing named folder, or any other failure).
    pub fn load_or_empty(sources: &Sources) -> io::Result<Self> {
        match Self::load(sources) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !sources.named => Ok(Self::default()),
            other => other,
        }
    }

    /// The workflows, in the order of the files.
    #[must_use]
    pub fn workflows(&self) -> &[Workflow] {
        &self.workflows
    }

    /// The workflow named `name`, by its name or one of its old names.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Workflow> {
        self.workflows
            .iter()
            .find(|w| w.name().as_str() == name || w.aliases.iter().any(|a| a.as_str() == name))
    }

    /// What the reading did, in counts and lines.
    #[must_use]
    pub fn report(&self) -> &ImportReport {
        &self.report
    }
}

#[cfg(test)]
mod tests {
    use super::{Library, Sources};
    use std::path::PathBuf;

    /// The default is the data name below the share place of each system: Unix and Windows from the same data.
    #[test]
    fn the_shipped_folder_is_below_the_share_place_of_the_system() {
        let unix = Sources::shipped_in(Some(PathBuf::from("/usr/share/freesynergy")));
        assert_eq!(
            unix.dir(),
            PathBuf::from("/usr/share/freesynergy/workflows")
        );
        let anchor = PathBuf::from(r"C:\Program Files\FreeSynergy");
        let windows = Sources::shipped_in(Some(anchor.clone()));
        assert_eq!(windows.dir(), anchor.join("workflows"));
        assert!(windows.dir().starts_with(&anchor));
        assert!(!windows.named);
    }

    /// Row `service.lists-package-folders`: a flow in `workflows/<module>/` is listed from the SHIPPED place (proposal B, W1).
    #[test]
    fn a_flow_in_a_package_folder_is_listed() {
        let flow = "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: shipped.flow\n  version: 0.0.1\ndo:\n  - one:\n      call: act:1.0.0@fs\n";
        let anchor = tempfile::tempdir().unwrap();
        let dir = anchor.path().join("workflows").join("workflow");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("shipped.flow.yaml"), flow).unwrap();
        let library =
            Library::load(&Sources::shipped_in(Some(anchor.path().to_path_buf()))).unwrap();
        assert_eq!(library.workflows().len(), 1);
    }

    /// No place from the system: an empty folder name, so nothing is read from the working folder and the list is empty.
    #[test]
    fn without_a_share_place_the_list_is_empty() {
        let none = Sources::shipped_in(None);
        assert!(none.dir().as_os_str().is_empty());
        assert_eq!(Library::load_or_empty(&none).unwrap().workflows().len(), 0);
    }

    /// An installation without flow files serves an empty list; a folder somebody named that is missing is an error.
    #[test]
    fn a_missing_shipped_folder_is_empty_and_a_missing_named_one_is_an_error() {
        let shipped = Sources {
            dir: "/nonexistent/fs-workflow-test".into(),
            named: false,
        };
        assert_eq!(
            Library::load_or_empty(&shipped).unwrap().workflows().len(),
            0
        );
        let named = Sources::new("/nonexistent/fs-workflow-test");
        assert!(Library::load_or_empty(&named).is_err());
    }
}
