//! Pattern: Value Object – the flat plan of a workflow: its steps in the shape the runner needs, and the document keys that bind it.

use fs_core_command::WorkflowName;
use fs_core_value::CheckedName as _;

use crate::{Arg, CallRef, Case, Next, SetPart, StepId, StepKindWord};

/// Pattern: Value Object – a step in the shape the runner needs: the task key and the parts that key needs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TaskStep {
    /// The id of the step.
    pub id: StepId,
    /// The task key; the registry finds the object by it.
    pub key: StepKindWord,
    /// `call`: what is called.
    pub call: Option<CallRef>,
    /// `call`: the arguments, by field name.
    pub with: Vec<Arg>,
    /// `do`: the steps of the sequence, in order (ids of steps of the same flat plan).
    pub body: Vec<StepId>,
    /// `switch`: the branches, first match wins.
    pub cases: Vec<Case>,
    /// `set`: the one typed value this step keeps.
    pub set: Option<SetPart>,
    /// The flow directive `then`: replaces [`Next::Continue`] after this step.
    pub then: Option<Next>,
}

impl TaskStep {
    /// A step of the task key `key` with no part; the constructors below and the readers fill the parts.
    #[must_use]
    pub fn bare(id: StepId, key: StepKindWord) -> Self {
        Self {
            id,
            key,
            call: None,
            with: Vec::new(),
            body: Vec::new(),
            cases: Vec::new(),
            set: None,
            then: None,
        }
    }

    /// A `call` step with arguments that may read the run's input.
    ///
    /// # Panics
    /// Never in a built crate: `call` is a task key of the standard list.
    #[must_use]
    pub fn call_with(id: StepId, call: CallRef, with: Vec<Arg>) -> Self {
        Self {
            call: Some(call),
            with,
            ..Self::bare(id, standard("call"))
        }
    }

    /// A `do` step over the steps `body`.
    ///
    /// # Panics
    /// Never in a built crate: `do` is a task key of the standard list.
    #[must_use]
    pub fn sequence(id: StepId, body: Vec<StepId>) -> Self {
        Self {
            body,
            ..Self::bare(id, standard("do"))
        }
    }

    /// A `switch` step over `cases`.
    ///
    /// # Panics
    /// Never in a built crate: `switch` is a task key of the standard list.
    #[must_use]
    pub fn switch(id: StepId, cases: Vec<Case>) -> Self {
        Self {
            cases,
            ..Self::bare(id, standard("switch"))
        }
    }

    /// With the flow directive `then`.
    #[must_use]
    pub fn then(mut self, next: Next) -> Self {
        self.then = Some(next);
        self
    }
}

/// A task key that is on the standard list by construction.
fn standard(word: &str) -> StepKindWord {
    StepKindWord::parse(word).expect("a task key of the standard")
}

/// Pattern: Value Object – the document keys that bind a workflow to a command word, as the file wrote them. They are part of the plan
/// bytes: a stored workflow whose binding changes never keeps its digest, so a resumed run never continues under another binding.
/// This holds the text, never a decision; a reader fills it from the file's metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanBinding {
    /// The program the workflow is for (`freesynergy.net:for`).
    pub program: Option<String>,
    /// The kind of the workflow (`freesynergy.net:kind`).
    pub kind: Option<String>,
    /// The command word it is bound to (`freesynergy.net:word`).
    pub word: Option<String>,
    /// The variant (`freesynergy.net:variant`).
    pub variant: Option<String>,
}

/// Pattern: Value Object – a workflow as the runner reads it: the flat list of its steps, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The workflow.
    pub name: WorkflowName,
    /// The document keys that bind it to a word.
    pub binding: PlanBinding,
    /// The steps; a `do` names its members by id.
    pub steps: Vec<TaskStep>,
}

impl Plan {
    /// A plan of `steps`.
    #[must_use]
    pub fn new(name: WorkflowName, steps: Vec<TaskStep>) -> Self {
        Self {
            name,
            binding: PlanBinding::default(),
            steps,
        }
    }

    /// The step with this id.
    #[must_use]
    pub fn get(&self, id: &StepId) -> Option<&TaskStep> {
        self.steps.iter().find(|s| &s.id == id)
    }

    /// The place of the step with this id.
    #[must_use]
    pub fn index_of(&self, id: &StepId) -> Option<usize> {
        self.steps.iter().position(|s| &s.id == id)
    }

    /// Whether the step with this id is a place of the flat plan itself, not the body of a `do`.
    #[must_use]
    pub fn is_top_level(&self, id: &StepId) -> bool {
        !self.steps.iter().any(|s| s.body.contains(id))
    }

    /// The first place at or after `from` whose step is not the body of a `do` (those run inside their `do`).
    #[must_use]
    pub fn top_from(&self, from: usize) -> Option<usize> {
        (from..self.steps.len()).find(|&i| {
            !self
                .steps
                .iter()
                .any(|s| s.body.contains(&self.steps[i].id))
        })
    }
}
