//! The command word a workflow is bound on: starting the workflow IS clearing that word.
//!
//! Pattern: Adapter (over the typed metadata of a workflow) – reads `freesynergy.net:for` + `freesynergy.net:word` through
//! `ActionBinding` and names the capability key of the word (`object.delete`). Whether a non-person may start the workflow is then
//! the DATA of that word (`human_only` in the module's declaration, read by the door), never a fixed seat class here.

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_types::CheckedName as _;
use fs_workflow::Workflow;
use fs_workflow_run::ActionBinding;

/// The capability key of the command word `workflow` is bound on: the kind in lower case, a dot, the word.
///
/// Fail closed: a workflow that names no binding, or a binding that does not read, is refused (`bad-binding`); it never falls back
/// to a word that would clear more.
///
/// # Errors
/// `bad-arguments` (detail `bad-binding`) when the binding is missing or unreadable.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn bound_word_of(workflow: &Workflow) -> Result<String, Refusal> {
    let binding = ActionBinding::read(workflow)
        .ok_or_else(|| Refusal::saying(&kinds::BAD_ARGUMENTS, "bad-binding"))?;
    Ok(format!(
        "{}.{}",
        binding.kind.as_str().to_ascii_lowercase(),
        binding.word.as_str()
    ))
}
