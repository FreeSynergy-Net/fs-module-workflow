//! Whether a workflow can be run or is a description only.
//!
//! Pattern: Value Object - the answer of the runner's own reading (`Plan::read`), never a second rule of this crate: a workflow is
//! `runnable` exactly when the runner reads every step of it, else it is `description-only` (some step has a task the runner does not know).

use fs_workflow::Workflow;
use fs_workflow_run::read_plan;

/// What the runner can do with a workflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// The runner reads every step.
    Runnable,
    /// At least one step has a task the runner does not know: the workflow is shown, never run.
    DescriptionOnly,
}

impl Status {
    /// The status of `workflow`, as the runner reads it.
    pub(crate) fn of(workflow: &Workflow) -> Self {
        if read_plan(workflow).is_ok() {
            Self::Runnable
        } else {
            Self::DescriptionOnly
        }
    }

    /// The word the list shows (a text object name of the module: `workflow.status.<word>`).
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Runnable => "runnable",
            Self::DescriptionOnly => "description-only",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Status;
    use fs_kernel_types::WorkflowName;
    use fs_kernel_types::{BasicValue as _, CheckedName as _, Text};
    use fs_workflow::{Shown, Step, StepId, StepKindWord, Workflow};

    fn workflow(kind: Option<&str>) -> Workflow {
        let title = Shown::Imported(Text::parse("A flow").unwrap());
        let mut flow = Workflow::new(WorkflowName::parse("a.flow").unwrap(), title);
        let mut step = Step::new(StepId::parse("one").unwrap());
        step.kind_word = kind.map(|k| StepKindWord::parse(k).unwrap());
        flow.add_step(step).unwrap();
        flow
    }

    /// Row `status.known-task`: a workflow whose steps the runner reads is runnable.
    #[test]
    fn a_workflow_the_runner_reads_is_runnable() {
        assert_eq!(Status::of(&workflow(Some("call"))), Status::Runnable);
        assert_eq!(Status::Runnable.word(), "runnable");
    }

    /// Row `status.unknown-task`: a step with no task the runner knows makes it a description only.
    #[test]
    fn a_step_without_a_known_task_makes_it_a_description_only() {
        assert_eq!(Status::of(&workflow(None)), Status::DescriptionOnly);
        assert_eq!(Status::DescriptionOnly.word(), "description-only");
    }
}
