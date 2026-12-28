//! Pattern: Port – what the handler needs from the workflow host, nothing more.

use fs_core_command::WorkflowName;
use fs_core_value::{CommandWord, ModuleName, ObjectId};
use fs_workflow_act::{ActStart, DeclaredInput};

/// The workflow a word resolved to for a caller, and the setting that chose it (`None`: the declared default).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The workflow to start.
    pub workflow: WorkflowName,
    /// The setting that chose this variant.
    pub setting: Option<String>,
}

/// The workflows the host knows. `V` is the verified call: the word is resolved FOR the caller, so the person's settings can choose the
/// variant of a bound workflow (direct, confirmed, step by step); the declared default answers when there is no setting.
pub trait Workflows<V> {
    /// The inputs the workflow declares, or `None` when there is no such workflow.
    fn declared_inputs(&self, name: &WorkflowName) -> Option<Vec<DeclaredInput>>;

    /// The workflow bound to the word of a module (the binding is data on the workflow object), or `None` when no workflow answers it.
    fn workflow_for_word(
        &self,
        by: &V,
        module: &ModuleName,
        word: &CommandWord,
    ) -> Option<Resolved>;
}

/// Why the runner did not start the run: a stable code (the wire shows it as a refusal code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartRefused(pub &'static str);

/// Starts a run for the verified call `by`.
pub trait Starter<V> {
    /// Starts the run and names it.
    ///
    /// # Errors
    /// [`StartRefused`] with the stable code.
    fn start(&self, by: &V, what: &ActStart) -> Result<ObjectId, StartRefused>;
}
