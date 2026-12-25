//! Pattern: Adapter (over the foreign part of a workflow) – reads the binding of a workflow record (`kind`, `word`) from its document data.

use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::contract_name::CommandWord;
use fs_workflow::{MetadataValue, Workflow};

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

/// The four bare names of the binding keys (`for`, `kind`, `word`, `variant`), each under the namespace `freesynergy.net`.
const BINDING_NAMES: [&str; 4] = ["for", "kind", "word", "variant"];

/// Checks that the document keys of `workflow` that look like binding keys ARE binding keys, written exactly, with a text as value.
///
/// A key that is exactly one of the four (`freesynergy.net:for` and so on) must hold a text. A key that only LOOKS like one (the same bare
/// name under another case, other spaces or another namespace prefix) is refused, never normalized and never ignored, so an author who
/// mistypes a key sees it. A value that is not typed at all (a list or a map) cannot be seen here: its key is not kept, and the binding
/// then simply lacks it, which the door refuses (`bad-binding`) when `kind` or `word` is the missing one.
///
/// # Errors
/// The key as written, for the first key that is not read as it must be.
pub(crate) fn check_binding_keys(workflow: &Workflow) -> Result<(), String> {
    for (key, value) in workflow.metadata.entries() {
        let written = key.as_str();
        let exact = BINDING_NAMES
            .iter()
            .any(|name| written.strip_prefix("freesynergy.net:") == Some(*name));
        if exact {
            if !matches!(value, MetadataValue::Text(_)) {
                return Err(written.to_owned());
            }
            continue;
        }
        let bare = written.rsplit(':').next().unwrap_or(written).trim();
        if BINDING_NAMES
            .iter()
            .any(|name| bare.eq_ignore_ascii_case(name))
        {
            return Err(written.to_owned());
        }
    }
    Ok(())
}
