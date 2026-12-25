//! Pattern: Adapter in a Registry – the format package that reads Serverless Workflow YAML files into the workflow module's
//! objects (`fs_workflow::Workflow`, `Step`, `Foreign`). It loses nothing: what has no object stays a foreign part.
//!
//! - [`SwfYaml`] is the `fs_kernel_interfaces::object::Format` of the package (reads only; export is a later slice).
//! - [`Walker`] is the thin reader over `serde_norway` (every key kept, order kept); `swf-core` is used only as the CHECK
//!   ([`SwfCheck`]): what it rejects or drops is named in the report, never trusted as the model (it drops the input of a `run` task).
//! - [`import_dir`] reads a folder of flows plus the alias table and gives the workflows and an [`ImportReport`].
//!
//! - [`flatten`] / [`Walker::walk_flat`] make nested `do` bodies flat steps with deterministic ids (for the runner).
//!
//! Expressions (`${ ... }`) are kept as text and never evaluated.

mod aliases;
mod bounded;
mod check;
mod directory;
mod expressions;
mod flatten;
mod foreign_part;
mod header;
mod made;
mod report;
mod spec;
mod step_parts;
mod step_walk;
mod swf_yaml;
mod walker;

pub use aliases::AliasTable;
pub use bounded::{FILE_LIMIT_BYTES, bounded_text};
pub use check::{FileCheck, StepCheck, SwfCheck};
pub use directory::{Imported, import_dir, import_dir_flat, import_shipped};
pub use flatten::flatten;
pub use made::{STEP_WORD, WORKFLOW_WORD};
pub use report::{FileReport, ImportReport};
pub use spec::{KIND, declaration, media_type, register};
pub use swf_yaml::SwfYaml;
pub use walker::{WalkProblem, Walked, Walker};

/// The media type of the files this package reads (the registry key of [`SwfYaml`]).
pub const MEDIA_TYPE: &str = "application/vnd.serverlessworkflow+yaml";
/// The media type of the foreign parts the package keeps (their text is plain YAML).
pub const FOREIGN_MEDIA_TYPE: &str = "application/yaml";
