//! Pattern: Value Object – the closed plan the runner runs: a sequence of call steps.

use fs_core_command::ParamName;
use fs_core_command::WorkflowName;
use fs_core_value::FieldPath;
use fs_core_value::{CommandWord, ModuleName, ProgramName};

/// The most steps of one plan.
pub const MAX_STEPS: usize = 16;

/// The digest of the plan the steps were read from (made by whoever reads the plan; the runner only records it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanDigest(Vec<u8>);

impl PlanDigest {
    /// A digest from its bytes.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }

    /// The bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Where an argument of a call comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgSource {
    /// A text written in the plan.
    Literal(String),
    /// The start's input of this name (`.input.<name>`).
    Input(ParamName),
    /// The record the action is about (the start's `subject`).
    Subject,
    /// A field of the answer of an EARLIER step of this plan (`.step.<step>.<field>`), by the place of that step (0-based). The place
    /// is always below the place of the step that reads it: the plan is a sequence, so an earlier step has answered when this one runs.
    Step {
        /// The place of the step whose answer is read.
        earlier: usize,
        /// Where in that answer the value stands.
        field: FieldPath,
    },
}

/// One call: a word of a module and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallStep {
    /// The module that owns the word.
    pub module: ModuleName,
    /// The word.
    pub word: CommandWord,
    /// The arguments, by name.
    pub args: Vec<(ParamName, ArgSource)>,
}

/// Why a plan is not a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// No step.
    Empty,
    /// More than [`MAX_STEPS`].
    TooLong,
    /// An argument reads the answer of a step that is not before the step that reads it (a later step or the step itself).
    ForwardReference,
}

/// The plan of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunPlan {
    workflow: WorkflowName,
    digest: PlanDigest,
    steps: Vec<CallStep>,
    program: Option<ProgramName>,
}

impl RunPlan {
    /// A plan.
    ///
    /// # Errors
    /// [`PlanError`] when there is no step, too many, or an argument reads a step that is not before it.
    pub fn new(
        workflow: WorkflowName,
        digest: PlanDigest,
        steps: Vec<CallStep>,
    ) -> Result<Self, PlanError> {
        if steps.is_empty() {
            return Err(PlanError::Empty);
        }
        if steps.len() > MAX_STEPS {
            return Err(PlanError::TooLong);
        }
        let forward = steps.iter().enumerate().any(|(at, step)| {
            step.args.iter().any(
                |(_, source)| matches!(source, ArgSource::Step { earlier, .. } if *earlier >= at),
            )
        });
        if forward {
            return Err(PlanError::ForwardReference);
        }
        Ok(Self {
            workflow,
            digest,
            steps,
            program: None,
        })
    }

    /// The same plan, bound to the program of an installed package (the `for` of the workflow): it runs only while that program is
    /// in the ACTIVE list of the host.
    #[must_use]
    pub fn for_program(mut self, program: ProgramName) -> Self {
        self.program = Some(program);
        self
    }

    /// The program the plan is bound to, if any.
    #[must_use]
    pub const fn program(&self) -> Option<&ProgramName> {
        self.program.as_ref()
    }

    /// The workflow.
    #[must_use]
    pub const fn workflow(&self) -> &WorkflowName {
        &self.workflow
    }

    /// The digest of the plan.
    #[must_use]
    pub const fn digest(&self) -> &PlanDigest {
        &self.digest
    }

    /// The steps, in order.
    #[must_use]
    pub fn steps(&self) -> &[CallStep] {
        &self.steps
    }
}
