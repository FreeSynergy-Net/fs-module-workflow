//! Pattern: Registry – the task objects by task key; fail closed on a key nobody can run.

use fs_interfaces::object::{Refused, Registry};
use fs_workflow::{StepKindWord, Workflow};

use crate::Task;

/// Why a workflow cannot be run: a step whose key has no task object, or no known key at all.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnknownTask {
    /// The step has no known task key (it is a `Foreign` step): its source is kept but never run.
    Foreign(fs_workflow::StepId),
    /// A known key of the standard that has no object yet.
    NoObject(StepKindWord),
}

/// Pattern: Registry – key → task object, filled by the composition root. Built once, read by every run.
#[derive(Default)]
pub struct TaskRegistry {
    tasks: Registry<dyn Task>,
}

impl TaskRegistry {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The registry with the objects of this crate (`call`, `do`, `switch`).
    #[must_use]
    pub fn standard() -> Self {
        todo!("WR-S1: register CallTask, DoTask, SwitchTask")
    }

    /// Adds a task object under its key.
    ///
    /// # Errors
    /// `Refused::Taken` when the key is used (no shadowing), `Refused::EmptyKey`.
    pub fn register(&mut self, task: Box<dyn Task>) -> Result<&mut Self, Refused> {
        self.tasks.register(task)?;
        Ok(self)
    }

    /// The object for a task key.
    #[must_use]
    pub fn get(&self, key: &StepKindWord) -> Option<&dyn Task> {
        let _ = key;
        todo!("WR-S1: look the key up")
    }

    /// Checks every step of `workflow` BEFORE the run starts: each has a known key and an object.
    ///
    /// # Errors
    /// The first step that cannot run ([`UnknownTask`]); nothing was run.
    pub fn check(&self, workflow: &Workflow) -> Result<(), UnknownTask> {
        let _ = workflow;
        todo!("WR-S1: refuse a workflow with a Foreign step or a key without an object")
    }
}
