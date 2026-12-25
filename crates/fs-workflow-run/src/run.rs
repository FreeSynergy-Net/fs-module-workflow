//! Pattern: Memento – the state of one run: what each step answered and what the door applied. Plain data, no rights.

use std::collections::BTreeMap;

use fs_kernel_decision::Answer;
use fs_kernel_interfaces::module::{Applied, Refusal, kinds};
use fs_kernel_interfaces::object::{Budget, STEPS, Trail};
use fs_kernel_types::WorkflowName;
use fs_workflow::StepId;

use fs_kernel_interfaces::module::Initiator;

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
    /// The steps that reported a result in their CURRENT pass (a step that runs again starts a new pass with [`Run::begin_pass`]).
    reported: std::collections::BTreeSet<StepId>,
    /// The steps that answered in their current pass.
    answered: std::collections::BTreeSet<StepId>,
    entered: u64,
    reached: Option<StepId>,
    /// The state the store already holds because a finished record ended the run in the same write (the runner moves nothing then).
    pub state_kept: Option<crate::RunState>,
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
            reported: std::collections::BTreeSet::new(),
            answered: std::collections::BTreeSet::new(),
            entered: 0,
            reached: None,
            state_kept: None,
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

    /// Notes what a step reported (in its current pass).
    pub fn note_result(&mut self, step: StepId, result: crate::StepResult) {
        self.reported.insert(step.clone());
        self.results.note(step, result);
    }

    /// Notes what a step answered (in its current pass).
    pub fn note_answer(&mut self, step: StepId, answer: Answer) {
        self.answered.insert(step.clone());
        self.answers.note(step, answer);
    }

    /// A step starts a new pass: what an EARLIER pass reported or answered is not this pass's. A mark per step, so a parent that noted
    /// before its children ran keeps its own.
    pub(crate) fn begin_pass(&mut self, step: &StepId) {
        self.reported.remove(step);
        self.answered.remove(step);
    }

    /// What `step` reported in THIS pass (empty when it reported nothing).
    pub(crate) fn reported_by(&self, step: &StepId) -> crate::StepResult {
        if self.reported.contains(step) {
            self.results.of(step).cloned().unwrap_or_default()
        } else {
            crate::StepResult::none()
        }
    }

    /// What `step` answered in THIS pass.
    pub(crate) fn answered_by(&self, step: &StepId) -> Option<Answer> {
        self.answered
            .contains(step)
            .then(|| self.answers.get(step))
            .flatten()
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

#[cfg(test)]
mod tests {
    use fs_kernel_interfaces::object::Budget;
    use fs_kernel_types::CheckedName as _;
    use fs_workflow::{MetadataValue, StepId};

    use super::*;
    use fs_workflow::FieldName;

    /// Row `run.reported-by-is-this-pass` (A4 M4): what a step reported in an EARLIER pass is not what this pass reported.
    #[test]
    fn a_later_pass_that_reports_nothing_records_nothing() {
        let name = fs_kernel_types::WorkflowName::parse("a.flow").unwrap();
        let mut run = Run::begin(name, Budget::default(), Trail::default());
        let step = StepId::parse("one").unwrap();
        let field = FieldName::parse("n").unwrap();
        let result = crate::StepResult::none()
            .with(field.clone(), MetadataValue::Whole(1))
            .unwrap();
        run.begin_pass(&step);
        run.note_result(step.clone(), result.clone());
        assert_eq!(run.reported_by(&step), result);
        run.begin_pass(&step);
        assert_eq!(run.reported_by(&step), crate::StepResult::none());
        assert!(
            run.results().of(&step).is_some(),
            "the earlier result stays readable"
        );
    }

    /// Row `run.answered-by-is-this-pass` (A2 M6): a step refused in pass 2 before it asked keeps no pass-1 answer; a parent that noted
    /// before its children ran keeps its own result (a mark per step, not one slot).
    #[test]
    fn the_pass_marks_are_per_step() {
        let name = fs_kernel_types::WorkflowName::parse("a.flow").unwrap();
        let mut run = Run::begin(name, Budget::default(), Trail::default());
        let (parent, child) = (
            StepId::parse("parent").unwrap(),
            StepId::parse("child").unwrap(),
        );
        run.begin_pass(&parent);
        run.note_answer(parent.clone(), Answer::Yes);
        run.begin_pass(&child);
        run.note_answer(child.clone(), Answer::No);
        assert_eq!(
            run.answered_by(&parent),
            Some(Answer::Yes),
            "the child's pass does not take the parent's mark"
        );
        run.begin_pass(&parent);
        assert_eq!(
            run.answered_by(&parent),
            None,
            "pass 2 has answered nothing yet"
        );
        assert_eq!(run.answered_by(&child), Some(Answer::No));
    }
}
