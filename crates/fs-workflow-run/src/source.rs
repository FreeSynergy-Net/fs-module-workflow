//! Pattern: Port (read side of a Repository) – where the runner finds a workflow record and the workflow bound to a word.

use std::future::Future;
use std::pin::Pin;

use fs_interfaces::module::Refusal;
use fs_interfaces::object::KindName;
use fs_types::contract_name::CommandWord;
use fs_workflow::{Workflow, WorkflowName};

/// Pattern: Value Object – a binding (data on the workflow object, CUT-object-layer §5a): this workflow is the action `word` for objects
/// of `kind` and everything that extends it. The roots sit on `Object` (`object.create.direct` ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionBinding {
    /// `for`: the kind the workflow is bound on.
    pub kind: KindName,
    /// `word`: the function word (`create`, `update`, `delete`, `restore`).
    pub word: CommandWord,
    /// The workflow that answers.
    pub workflow: WorkflowName,
}

/// What a read of the source brings: a boxed local future.
pub type Reading<'a, T> = Pin<Box<dyn Future<Output = Result<T, Refusal>> + 'a>>;

/// Pattern: Port – the workflow records live ONLY in the store (YAML is import only); the runner reads them through this port, which
/// the host implements over the link. The runner never writes a record.
pub trait WorkflowSource {
    /// The workflow of this name (its own layer on top of the shipped one, resolved).
    fn workflow<'a>(&'a self, name: &'a WorkflowName) -> Reading<'a, Option<Workflow>>;

    /// The bindings of a word, every kind (the nearest-kind walk of §5a is the resolved kind's, not the runner's).
    fn bindings<'a>(&'a self, word: &'a CommandWord) -> Reading<'a, Vec<ActionBinding>>;
}
