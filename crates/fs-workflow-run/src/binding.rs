//! Pattern: Adapter (over the foreign part of a workflow) – reads the binding of a workflow record (`kind`, `word`) from its document data.

use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::contract_name::CommandWord;
use fs_workflow::Workflow;

use crate::ActionBinding;

/// The document metadata key that names the kind a workflow is bound on. The key `freesynergy.net:for` is NOT read here: it names a
/// program (or, in a file made before this change, a kind), and a binding never depends on what it holds.
const KIND: &str = "freesynergy.net:kind";
/// The document metadata key that names the function word a workflow answers.
const WORD: &str = "freesynergy.net:word";

impl ActionBinding {
    /// The binding written in the typed document metadata of `workflow`; `None` when it has none or a part does not read (never guessed).
    #[must_use]
    pub fn read(workflow: &Workflow) -> Option<Self> {
        Some(Self {
            kind: KindName::parse(workflow.metadata.text(KIND)?).ok()?,
            word: CommandWord::parse(workflow.metadata.text(WORD)?).ok()?,
            workflow: workflow.name().clone(),
        })
    }
}
