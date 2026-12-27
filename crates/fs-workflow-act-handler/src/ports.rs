//! Pattern: Port – what the handler needs from the workflow host, nothing more.

use fs_core_command::WorkflowName;
use fs_core_value::{CommandWord, ModuleName, ObjectId};
use fs_workflow_act::{ActStart, DeclaredInput};

/// The workflows the host knows.
pub trait Workflows {
    /// The inputs the workflow declares, or `None` when there is no such workflow.
    fn declared_inputs(&self, name: &WorkflowName) -> Option<Vec<DeclaredInput>>;

    /// The workflow bound to the word of a module (the binding is data on the workflow object), or `None` when no workflow answers it.
    fn workflow_for_word(&self, module: &ModuleName, word: &CommandWord) -> Option<WorkflowName>;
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
