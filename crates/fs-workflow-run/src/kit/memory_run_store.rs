//! Pattern: Fake – an in-memory [`RunStore`] that judges like the real one: append-only, a state that only moves forward, an ended run
//! never grows, and a switch that makes the next write fail (to see that a step is not done when its `Started` record cannot be kept).

use std::cell::{Cell, RefCell};

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_types::WorkflowName;

use crate::{RecordName, RunHistory, RunId, RunOrigin, RunState, RunStore, StepRecord, Stored};

/// The fake store.
#[derive(Default)]
pub struct MemoryRunStore {
    runs: RefCell<Vec<(RunId, RunHistory)>>,
    /// Refuse the n-th append from now on (counted from 1, 0 = never).
    pub fail_append_from: Cell<usize>,
    appended: Cell<usize>,
    consents: RefCell<crate::kit::ConsentBook>,
}

impl MemoryRunStore {
    /// The run with this id as it is stored.
    #[must_use]
    pub fn get(&self, run: &RunId) -> Option<RunHistory> {
        self.runs
            .borrow()
            .iter()
            .find(|(id, _)| id == run)
            .map(|(_, h)| h.clone())
    }

    /// The guard grants a consent for exactly one start.
    pub fn grant(&self, consent: &str, start: crate::ConsentStart) {
        self.consents.borrow_mut().grant(consent, start);
    }

    /// The id of the first run.
    #[must_use]
    pub fn first(&self) -> Option<RunId> {
        self.runs.borrow().first().map(|(id, _)| id.clone())
    }
}

fn gone() -> Refusal {
    Refusal::saying(&kinds::NOT_FOUND, "no such run")
}

impl RunStore for MemoryRunStore {
    fn begin<'a>(&'a self, workflow: &'a WorkflowName, origin: RunOrigin) -> Stored<'a, RunId> {
        Box::pin(async move {
            // the consent is used up as the run begins: both or neither
            if let Some((consent, start)) = origin.consent_start(workflow) {
                self.consents.borrow_mut().use_up(&consent, &start)?;
            }
            let id = RunId::of(&format!("run-{}", self.runs.borrow().len() + 1));
            let history = RunHistory {
                workflow: workflow.clone(),
                origin,
                state: RunState::Running,
                result: None,
                steps: Vec::new(),
            };
            self.runs.borrow_mut().push((id.clone(), history));
            Ok(id)
        })
    }

    fn append<'a>(&'a self, run: &'a RunId, record: StepRecord) -> Stored<'a, ()> {
        Box::pin(async move {
            self.appended.set(self.appended.get() + 1);
            let from = self.fail_append_from.get();
            if from != 0 && self.appended.get() >= from {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "the store refuses"));
            }
            let mut runs = self.runs.borrow_mut();
            let (_, history) = runs.iter_mut().find(|(id, _)| id == run).ok_or_else(gone)?;
            if history.state.ended() {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "the run is ended"));
            }
            history.steps.push(record);
            Ok(())
        })
    }

    fn finish<'a>(&'a self, run: &'a RunId, record: StepRecord, to: RunState) -> Stored<'a, ()> {
        Box::pin(async move {
            self.appended.set(self.appended.get() + 1);
            let from = self.fail_append_from.get();
            if from != 0 && self.appended.get() >= from {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "the store refuses"));
            }
            let mut runs = self.runs.borrow_mut();
            let (_, history) = runs.iter_mut().find(|(id, _)| id == run).ok_or_else(gone)?;
            if history.state.ended() {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "the run is ended"));
            }
            if record.is_started() || !history.state.may_become(to) {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "a run only moves forward",
                ));
            }
            history.steps.push(record);
            history.state = to;
            Ok(())
        })
    }

    fn move_to<'a>(&'a self, run: &'a RunId, to: RunState) -> Stored<'a, ()> {
        Box::pin(async move {
            let mut runs = self.runs.borrow_mut();
            let (_, history) = runs.iter_mut().find(|(id, _)| id == run).ok_or_else(gone)?;
            if !history.state.may_become(to) {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "a run only moves forward",
                ));
            }
            history.state = to;
            Ok(())
        })
    }

    fn mark_lost<'a>(&'a self, run: &'a RunId) -> Stored<'a, ()> {
        Box::pin(async move {
            let mut runs = self.runs.borrow_mut();
            let (_, history) = runs.iter_mut().find(|(id, _)| id == run).ok_or_else(gone)?;
            if !history.state.may_be_lost() {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "only a running or waiting run is lost",
                ));
            }
            history.state = RunState::Lost;
            Ok(())
        })
    }

    fn set_result<'a>(&'a self, run: &'a RunId, result: RecordName) -> Stored<'a, ()> {
        Box::pin(async move {
            let mut runs = self.runs.borrow_mut();
            let (_, history) = runs.iter_mut().find(|(id, _)| id == run).ok_or_else(gone)?;
            if !history.state.may_hold_result() || history.result.is_some() {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "the result is written once, when the run is done or failed",
                ));
            }
            history.result = Some(result);
            Ok(())
        })
    }

    fn history<'a>(&'a self, run: &'a RunId) -> Stored<'a, Option<RunHistory>> {
        Box::pin(async move { Ok(self.get(run)) })
    }
}
