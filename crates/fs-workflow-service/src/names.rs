//! The names the module is reached by: the socket and data folder name, the provider, the forms and the scope words.
//!
//! Pattern: Constant Registry - the one place of these names; plain values, nothing is read.

/// The name of the module for the socket (`$XDG_RUNTIME_DIR/freesynergy/workflow.sock`), the data folder and `Control.version`.
pub const PROGRAM: &str = "workflow";
/// Who provides, as `hello` says it.
pub const PROVIDER: &str = "workflow";
/// The level of the form source this module serves (`form_source_level` of `commands.toml`).
pub const LEVEL: u32 = 1;

/// The kind of the workflows (`commands.toml`).
pub const KIND_WORKFLOWS: &str = "workflows";
/// The kind of the steps (`commands.toml`).
pub const KIND_STEPS: &str = "steps";

/// The object the read commands name (`object` of `workflow.list` and `workflow.get` in `commands.toml`).
pub const KIND_OBJECT: &str = "Workflow";

/// The list of the workflows.
pub const FORM_ROWS: &str = "rows@1.2.0";
/// One workflow.
pub const FORM_RECORD: &str = "single-record@1.3.0";
/// The steps of one workflow as cards in columns.
pub const FORM_CARDS: &str = "cards-in-columns@1.4.0";

/// The scope of the cards: `workflow:<name>`.
pub const SCOPE_WORKFLOW: &str = "workflow:";

/// The filter leaf of the list: "the name or the title contains this text".
pub const SEARCH_LEAF: &str = "workflow.name";
