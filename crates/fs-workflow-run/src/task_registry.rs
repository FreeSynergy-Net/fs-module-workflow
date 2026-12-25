//! Pattern: Registry – the task objects by task key; fail closed on a plan nobody can run.

use fs_kernel_interfaces::object::{Refused, Registry};
use fs_kernel_types::CheckedName;
use fs_workflow::{CallRef, StepId, StepKindWord};

use fs_kernel_decision::Answer;

use crate::{CallTargets, CallTask, DoTask, Plan, SwitchTask, Task};
use fs_workflow::Next;

/// Why a plan cannot be run. Found by [`TaskRegistry::check`] BEFORE the first step.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnknownTask {
    /// The step has no known task key (it is a `Foreign` step): its source is kept but never run.
    Foreign(StepId),
    /// A known key of the standard that has no object yet.
    NoObject {
        /// The step.
        step: StepId,
        /// Its key.
        key: StepKindWord,
    },
    /// The namespace of the call has no [`CallTarget`](crate::CallTarget).
    NoTarget {
        /// The step.
        step: StepId,
        /// The call.
        call: CallRef,
    },
    /// A decision call is not followed at once by a `switch` that reads its answer (or its flow `then` jumps past it): a `No` or an
    /// `Open` could fall through into the next command.
    DecisionNotSwitched {
        /// The decision call.
        step: StepId,
    },
    /// The `switch` after a decision call has no case for this answer.
    DecisionUncovered {
        /// The decision call.
        step: StepId,
        /// The answer no case is for.
        answer: Answer,
    },
    /// A part of the step (`with`, `do`, `switch`, `then`) does not read as its closed shape: refused, never guessed.
    BadPart {
        /// The step.
        step: StepId,
        /// The part.
        part: &'static str,
    },
    /// The importer could not read a part of the step as its closed shape (`Step::unread_parts`): the workflow is shown, never run, until it
    /// is imported again from a file that reads.
    Unread {
        /// The step.
        step: StepId,
        /// The name of the first part that did not read.
        part: String,
    },
    /// A document key that binds the workflow to a word is not read as it must be: its value is not a text, or its name is a look-alike
    /// of one of the four binding keys (another case, another namespace prefix). Refused with the key named, so an author sees the typo.
    BadBinding {
        /// The key as the file wrote it.
        key: String,
    },
    /// A step names a step that is not in the plan.
    Dangling {
        /// The step that names.
        step: StepId,
        /// The missing one.
        missing: StepId,
    },
}

impl UnknownTask {
    /// The step that cannot run; `None` when the refusal is about the document (a binding key) and not about one step.
    #[must_use]
    pub fn step(&self) -> Option<&StepId> {
        match self {
            Self::Foreign(step)
            | Self::DecisionNotSwitched { step }
            | Self::DecisionUncovered { step, .. }
            | Self::NoObject { step, .. }
            | Self::NoTarget { step, .. }
            | Self::BadPart { step, .. }
            | Self::Unread { step, .. }
            | Self::Dangling { step, .. } => Some(step),
            Self::BadBinding { .. } => None,
        }
    }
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
    ///
    /// # Panics
    /// Never in a built crate: the three keys are distinct.
    #[must_use]
    pub fn standard() -> Self {
        let mut registry = Self::new();
        registry
            .register(Box::new(CallTask))
            .expect("distinct keys");
        registry.register(Box::new(DoTask)).expect("distinct keys");
        registry
            .register(Box::new(SwitchTask))
            .expect("distinct keys");
        registry
            .register(Box::new(crate::SetTask))
            .expect("distinct keys");
        registry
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
        self.tasks.get(key.as_str())
    }

    /// Checks every step of `plan` BEFORE the run starts: each key has an object, each call has a target for its namespace, each
    /// step a step names exists.
    ///
    /// # Errors
    /// The first step that cannot run ([`UnknownTask`]); nothing was run.
    pub fn check(&self, plan: &Plan, targets: &CallTargets) -> Result<(), UnknownTask> {
        for step in &plan.steps {
            if self.get(&step.key).is_none() {
                return Err(UnknownTask::NoObject {
                    step: step.id.clone(),
                    key: step.key.clone(),
                });
            }
            if let Some(call) = &step.call
                && !targets.has(call)
            {
                return Err(UnknownTask::NoTarget {
                    step: step.id.clone(),
                    call: call.clone(),
                });
            }
            let mut named: Vec<&StepId> = step
                .body
                .iter()
                .chain(step.cases.iter().flat_map(|c| c.test.reads()))
                .chain(step.set.as_ref().and_then(fs_workflow::SetPart::reads))
                .collect();
            let nexts = step.cases.iter().map(|c| &c.then).chain(step.then.as_ref());
            named.extend(nexts.filter_map(|n| match n {
                Next::Goto(id) => Some(id),
                _ => None,
            }));
            for id in named {
                if plan.get(id).is_none() {
                    return Err(UnknownTask::Dangling {
                        step: step.id.clone(),
                        missing: id.clone(),
                    });
                }
            }
        }
        crate::decision_guard::check(plan, targets)
    }
}
