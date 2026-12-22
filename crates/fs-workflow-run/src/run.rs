//! Pattern: Memento – the state of one run: what each step answered and what the door applied. Plain data, no rights.

use std::collections::BTreeMap;

use fs_interfaces::module::{Applied, Refusal, kinds};
use fs_interfaces::object::{Budget, STEPS, Trail};
use fs_kernel_decision::Answer;
use fs_types::WorkflowName;
use fs_workflow::StepId;

use fs_interfaces::module::Initiator;

use crate::{Results, StepTrace, Subject};

/// The answers of the steps that ran, by step id (what a `switch` reads).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answers(BTreeMap<StepId, Answer>);

impl Answers {
    /// The answer of a step if it ran and asked.
    #[must_use]
    pub fn get(&self, step: &StepId) -> Option<Answer> {
        self.0.get(step).copied()
    }

    /// The answer of a step; a step that did not run answers `Open`, never `Yes`.
    #[must_use]
    pub fn of(&self, step: &StepId) -> Answer {
        self.get(step).unwrap_or(Answer::Open)
    }

    /// Notes the answer of a step.
    pub fn note(&mut self, step: StepId, answer: Answer) {
        self.0.insert(step, answer);
    }
}

/// Pattern: Memento – one run of one workflow. The limits are a [`Budget`] (counter `steps`: a counter that is not listed allows
/// nothing); the [`Trail`] guards workflows that call workflows.
#[derive(Debug)]
#[must_use]
pub struct Run {
    /// Which workflow runs.
    pub workflow: WorkflowName,
    /// The answers so far.
    pub answers: Answers,
    /// What the door applied so far, in order (undo = reverting these units, which the host keeps).
    pub applied: Vec<Applied>,
    /// The steps that ran, in the order they ended.
    pub trace: Vec<StepTrace>,
    /// The limits of this run.
    pub budget: Budget,
    /// The workflows above this run.
    pub trail: Trail,
    /// What the run is about; merged into the arguments of every `call` step. Private and set once, before the run starts: the
    /// subject cannot change between the start check of the references and the step that reads them.
    input: Subject,
    /// Who started the run, as the host handed it in (never from a flow file or the subject); `None` = nobody said.
    initiator: Option<Initiator>,
    results: Results,
    entered: u64,
    reached: Option<StepId>,
}

impl Run {
    /// A run of `workflow` with `budget`, nothing done yet.
    pub fn begin(workflow: WorkflowName, budget: Budget, trail: Trail) -> Self {
        Self {
            workflow,
            answers: Answers::default(),
            applied: Vec::new(),
            trace: Vec::new(),
            budget,
            trail,
            input: Subject::none(),
            initiator: None,
            results: Results::default(),
            entered: 0,
            reached: None,
        }
    }

    /// The same run about `input` (the typed subject).
    pub fn about(mut self, input: Subject) -> Self {
        self.input = input;
        self
    }

    /// The same run started by `initiator`.
    pub fn started_by(mut self, initiator: Initiator) -> Self {
        self.initiator = Some(initiator);
        self
    }

    /// The results of the steps that ran (written only by [`Run::note_result`]).
    #[must_use]
    pub fn results(&self) -> &Results {
        &self.results
    }

    /// Notes what a step reported.
    pub fn note_result(&mut self, step: StepId, result: crate::StepResult) {
        self.results.note(step, result);
    }

    /// What the run is about.
    #[must_use]
    pub fn input(&self) -> &Subject {
        &self.input
    }

    /// What an argument may read in this run.
    #[must_use]
    pub fn sources(&self) -> crate::Sources<'_> {
        crate::Sources {
            subject: &self.input,
            initiator: self.initiator,
            results: &self.results,
        }
    }

    /// The last step that was entered (where a refusal happened).
    #[must_use]
    pub fn reached(&self) -> Option<&StepId> {
        self.reached.as_ref()
    }

    /// Enters a step: counts it, refuses when the budget of `steps` is used up.
    ///
    /// # Errors
    /// `forbidden`: the run used its `steps`.
    pub fn enter(&mut self, step: &StepId) -> Result<(), Box<Refusal>> {
        self.reached = Some(step.clone());
        self.entered += 1;
        if self.entered > self.budget.limit(STEPS) {
            return Err(Box::new(Refusal::saying(
                &kinds::FORBIDDEN,
                "the run used its steps",
            )));
        }
        Ok(())
    }
}
