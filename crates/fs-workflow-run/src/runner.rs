//! Pattern: Facade over the Interpreter – the one object a component or a host starts a workflow through.

use fs_interfaces::object::{Budget, Dispatch, KindName};
use fs_types::contract_name::CommandWord;
use fs_workflow::WorkflowName;

use crate::{ActionBinding, CallTargets, RunReport, TaskRegistry, WorkflowSource};

/// Pattern: Facade – runs a chosen workflow under the caller's own link. It holds no rights: what it sends the door judges.
pub struct Runner<'a> {
    tasks: &'a TaskRegistry,
    targets: &'a CallTargets,
    link: &'a dyn Dispatch,
    source: &'a dyn WorkflowSource,
    budget: Budget,
}

impl<'a> Runner<'a> {
    /// A runner over the caller's link, the registries and the source of workflow records, with the limits of its runs.
    #[must_use]
    pub fn new(
        tasks: &'a TaskRegistry,
        targets: &'a CallTargets,
        link: &'a dyn Dispatch,
        source: &'a dyn WorkflowSource,
        budget: Budget,
    ) -> Self {
        Self {
            tasks,
            targets,
            link,
            source,
            budget,
        }
    }

    /// Runs the workflow `name`. A workflow with a step the registry cannot run is refused BEFORE the first step.
    pub async fn run(&self, name: &WorkflowName) -> RunReport {
        let _ = (
            name,
            self.tasks,
            self.targets,
            self.link,
            self.source,
            &self.budget,
        );
        todo!(
            "WR-S1: read the workflow, TaskRegistry::check, Run::begin, step by step through the registered Task; stop at the budget"
        )
    }

    /// The workflow bound to `word` for objects of `kind`: the nearest binding on `kind` or its ancestors (`ancestors` nearest first,
    /// ending with `Object`), or the one the settings value `action.<word>` chose and that is eligible.
    ///
    /// `None` is never the answer for a kind that extends `Object`; a conflict of two parents is refused at kind resolution, not here.
    #[must_use]
    pub fn bound(
        &self,
        bindings: &[ActionBinding],
        kind: &KindName,
        ancestors: &[KindName],
        word: &CommandWord,
    ) -> Option<WorkflowName> {
        let _ = (bindings, kind, ancestors, word);
        todo!(
            "WR-S4: first binding walking kind, then ancestors; the kind's resolved offers() is preferred when the host gives it"
        )
    }
}
