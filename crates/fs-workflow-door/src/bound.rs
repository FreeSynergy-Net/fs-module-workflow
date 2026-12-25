//! The command word a workflow is bound on: starting the workflow IS clearing that word.
//!
//! Pattern: Adapter (over the typed metadata of a workflow) + Port (`WordOwners`) – reads `freesynergy.net:kind` (the kind) and
//! `freesynergy.net:word` through `ActionBinding`, then finds the ONE command of the kind's OWNER whose facts say that kind and that
//! word. The key is never built from the kind name (a real declaration has `files.delete` for the kind Entry); the declaration comes
//! from the host's installed sheets through the port, never from this module's own sheet and never from the caller. Whether a
//! non-person may start is then the DATA of that word (`human_only`, the ai facts), read by the door.

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_workflow::Workflow;
use fs_workflow_run::ActionBinding;

/// Pattern: Port – who owns a kind: the declaration of the module that declares the commands of `kind`.
pub trait WordOwners {
    /// The owner's declaration for `kind`; `None` when no installed module owns it.
    fn declaration_of(&self, kind: &KindName) -> Option<&Declaration>;
}

/// Pattern: Fake – a fixed table kind -> declaration (the host's installed sheets, as the tests and a first host adapter hold them).
#[derive(Default)]
pub struct OwnerTable(BTreeMap<String, Declaration>);

impl OwnerTable {
    /// With the declaration of the module that owns `kind`.
    #[must_use]
    pub fn owning(mut self, kind: &str, declaration: Declaration) -> Self {
        self.0.insert(kind.to_owned(), declaration);
        self
    }
}

impl WordOwners for OwnerTable {
    fn declaration_of(&self, kind: &KindName) -> Option<&Declaration> {
        self.0.get(kind.as_str())
    }
}

fn bad(detail: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, detail)
}

/// The capability key of the command word `workflow` is bound on, and the declaration that holds its facts.
///
/// The command is the one of the kind's owner that is for that kind and whose last key segment is the word. Fail closed: no binding,
/// no owner, no match or several matches is refused (`bad-binding`, `no-owner`, `no-word`, `many-words`); nothing is guessed.
///
/// # Errors
/// `bad-arguments` with one of the details above.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn bound_word_of<'a>(
    workflow: &Workflow,
    owners: &'a dyn WordOwners,
) -> Result<(String, &'a Declaration), Refusal> {
    let binding = ActionBinding::read(workflow).ok_or_else(|| bad("bad-binding"))?;
    let declaration = owners
        .declaration_of(&binding.kind)
        .ok_or_else(|| bad("no-owner"))?;
    let word = binding.word.as_str();
    let mut found = declaration.keys().filter(|key| {
        key.rsplit('.').next() == Some(word)
            && declaration
                .get(key)
                .is_some_and(|facts| facts.kind == binding.kind)
    });
    let key = found.next().ok_or_else(|| bad("no-word"))?;
    if found.next().is_some() {
        return Err(bad("many-words"));
    }
    Ok((key.to_owned(), declaration))
}
