//! Pattern: Composite (an ordered list of steps under one named root; the read slice builds it, nothing edits it yet).

use crate::{Body, Foreign, Metadata, Shown, Step, WorkflowProblem};
use fs_kernel_types::WorkflowName;
use fs_kernel_types::{MultilineText, Text};

/// Pattern: Composite – a workflow as the read slice shows it: the fields of the kind `workflows`. The steps keep the order of
/// the source; the id of a step is unique in the list. Nothing here runs or evaluates.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Workflow {
    name: WorkflowName,
    /// What a person reads as the name.
    pub title: Shown<Text>,
    /// What the workflow is for.
    pub summary: Option<Shown<MultilineText>>,
    /// Old names that still find this workflow.
    pub aliases: Vec<WorkflowName>,
    /// Parts of the source that belong to the whole workflow (the leading comment block, unknown top-level keys).
    pub foreign: Vec<Foreign>,
    /// The typed entries of `document.metadata` (the importer reads them once; the whole mapping stays in a foreign part too).
    pub metadata: Metadata,
    steps: Vec<Step>,
    body: Body,
}

impl Workflow {
    /// A workflow with a name and a title and no steps.
    #[must_use]
    pub fn new(name: WorkflowName, title: Shown<Text>) -> Self {
        Self {
            name,
            title,
            summary: None,
            aliases: Vec::new(),
            foreign: Vec::new(),
            metadata: Metadata::none(),
            steps: Vec::new(),
            body: Body::empty(),
        }
    }

    /// Adds `step` at the end and sets its position.
    ///
    /// # Errors
    /// [`WorkflowProblem::DuplicateStep`]: a step with this id is already in the list (the workflow is unchanged).
    pub fn add_step(&mut self, step: Step) -> Result<(), WorkflowProblem> {
        if self.steps.iter().any(|s| s.id() == step.id()) {
            return Err(WorkflowProblem::DuplicateStep(step.id().clone()));
        }
        let position = u32::try_from(self.steps.len()).unwrap_or(u32::MAX);
        self.steps.push(step.placed(position));
        Ok(())
    }

    /// The name.
    #[must_use]
    pub fn name(&self) -> &WorkflowName {
        &self.name
    }

    /// The steps in the order of the source.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The reserved body: always empty.
    #[must_use]
    pub fn body(&self) -> &Body {
        &self.body
    }

    /// How many parts of the source have no object: those of the workflow and of all its steps.
    #[must_use]
    pub fn foreign_count(&self) -> usize {
        self.foreign.len() + self.steps.iter().map(|s| s.foreign.len()).sum::<usize>()
    }
}
