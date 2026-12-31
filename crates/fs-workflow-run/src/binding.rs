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
        // every reader refuses a look-alike or an unreadable binding key, so the door does too (not only the plan read)
        check_binding_keys(workflow).ok()?;
        Some(Self {
            kind: KindName::parse(workflow.metadata.text(KIND)?).ok()?,
            word: CommandWord::parse(workflow.metadata.text(WORD)?).ok()?,
            workflow: workflow.name().clone(),
        })
    }
}

/// The five bare names of the binding keys (`for`, `kind`, `word`, `variant`, `flow`), each under the namespace `freesynergy.net`.
const BINDING_NAMES: [&str; 5] = ["for", "kind", "word", "variant", "flow"];
/// The namespace of the document keys this module owns.
const NAMESPACE: &str = "freesynergy.net:";
/// Every document key of that namespace the module knows: the four binding keys, `group` (data only) and `profile` (read by the door).
const KNOWN_BARE: [&str; 7] = ["for", "kind", "word", "variant", "flow", "group", "profile"];

/// Checks the document keys of `workflow` that could bind it.
///
/// 1. The namespace `freesynergy.net:` is CLOSED: a key under it that is not one of the six known words is refused, so a typo or a
///    look-alike (another case, a non-ASCII letter such as a Cyrillic "і") can never silently lose a binding key.
/// 2. A key that is exactly one of the four binding keys must hold a text.
/// 3. A key outside the namespace whose bare name is one of the four (another case, another prefix, none) is refused: it is a
///    look-alike, never ignored and never normalized. This includes the key of a foreign namespace that happens to be named `kind`: such
///    an imported flow gets an honest reason and may be renamed.
/// 4. The same holds for the NAMES of untyped entries (a list or a map as value, or a key with a space), which the importer keeps: an
///    untyped value under a binding key, or under any key outside the six words in the namespace, is refused. When the importer lost
///    some names (more entries than it keeps, or a stored record from before the names were kept), the check refuses: it cannot know.
///
/// # Errors
/// The key as written (or `<names not kept>`), for the first key that is not read as it must be.
pub(crate) fn check_binding_keys(workflow: &Workflow) -> Result<(), String> {
    for (key, value) in workflow.metadata.entries() {
        let written = key.as_str();
        check_name(written)?;
        let is_binding = BINDING_NAMES
            .iter()
            .any(|name| written.strip_prefix(NAMESPACE) == Some(*name));
        if is_binding && !matches!(value, MetadataValue::Text(_)) {
            return Err(written.to_owned());
        }
    }
    for written in workflow.metadata.untyped_names() {
        check_name(written)?;
        // an untyped value under an exact binding key can never be read: it is refused, not read as absent
        if BINDING_NAMES
            .iter()
            .any(|name| written.strip_prefix(NAMESPACE) == Some(*name))
        {
            return Err(written.clone());
        }
    }
    if workflow.metadata.names_dropped() {
        return Err("<names not kept>".to_owned());
    }
    Ok(())
}

/// One key name against the closed namespace and the look-alike rule (see [`check_binding_keys`]).
fn check_name(written: &str) -> Result<(), String> {
    if let Some(bare) = written.strip_prefix(NAMESPACE) {
        return if KNOWN_BARE.contains(&bare) {
            Ok(())
        } else {
            Err(written.to_owned())
        };
    }
    let bare = written.rsplit(':').next().unwrap_or(written).trim();
    if BINDING_NAMES
        .iter()
        .any(|name| bare.eq_ignore_ascii_case(name))
    {
        return Err(written.to_owned());
    }
    Ok(())
}
