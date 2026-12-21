//! Pattern: Adapter (over the foreign part of a workflow) – reads the binding of a workflow record (`for`, `word`) from its document data.

use fs_interfaces::object::KindName;
use fs_types::contract_name::CommandWord;
use fs_types::{BasicValue as _, CheckedName as _};
use fs_workflow::Workflow;
use serde_norway::Value as Yaml;

use crate::ActionBinding;

/// The document metadata key that names the kind a workflow is bound on.
const FOR: &str = "freesynergy.net:for";
/// The document metadata key that names the function word a workflow answers.
const WORD: &str = "freesynergy.net:word";

impl ActionBinding {
    /// The binding written in the document data of `workflow`; `None` when it has none or a part does not read (never guessed).
    #[must_use]
    pub fn read(workflow: &Workflow) -> Option<Self> {
        workflow.foreign.iter().find_map(|part| {
            let top: Yaml = serde_norway::from_str(&part.source().canonical()).ok()?;
            let meta = top.get("document")?.get("metadata")?;
            Some(Self {
                kind: KindName::parse(meta.get(FOR)?.as_str()?).ok()?,
                word: CommandWord::parse(meta.get(WORD)?.as_str()?).ok()?,
                workflow: workflow.name().clone(),
            })
        })
    }
}
