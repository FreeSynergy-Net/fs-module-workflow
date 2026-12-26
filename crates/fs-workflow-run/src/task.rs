//! Pattern: Interpreter (Command objects in a Registry) – ONE object per task key, behind ONE trait.

use std::future::Future;
use std::pin::Pin;

use fs_kernel_decision::Pending;
use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::{Dispatch, Keyed};

use crate::{CallTargets, Run, StepTrace, TaskRegistry};
use fs_workflow::Next;
use fs_workflow::{Plan, TaskStep};

/// What one step did.
#[derive(Debug)]
#[must_use]
pub enum TaskOutcome {
    /// Done; the run goes on here.
    Next(Next),
    /// An operator has not answered yet (`Open`): nothing was done, the run waits. Never read as yes.
    Waiting(Pending),
    /// The step was refused (by the door, by an operator, or by the runner's own limits); the run stops.
    Refused(Box<Refusal>),
}

impl TaskOutcome {
    /// A step refused because its own parts do not fit its key.
    pub fn bad(detail: &str) -> Self {
        Self::Refused(Box::new(Refusal::saying(&kinds::BAD_ARGUMENTS, detail)))
    }
}

/// A step that is running: a boxed local future (modules run in a `LocalSet`), like `fs_kernel_interfaces::object::Reply`.
pub type Running<'a> = Pin<Box<dyn Future<Output = TaskOutcome> + 'a>>;

/// Pattern: Parameter Object – what a task may reach: the caller's link, the call targets, the registry (a `do` runs other steps) and
/// the plan. Nothing here carries rights; a run never reaches further than its caller's own link.
pub struct World<'a> {
    /// The caller's own link; the door behind it stamps the caller.
    pub link: &'a dyn Dispatch,
    /// Where a `call` goes.
    pub targets: &'a CallTargets,
    /// All task objects.
    pub tasks: &'a TaskRegistry,
    /// The workflow that runs.
    pub plan: &'a Plan,
    /// Where the history of this run is kept, with the id of this run; none = the history is not kept.
    pub store: Option<(&'a dyn crate::RunStore, &'a crate::RunId)>,
}

impl<'a> World<'a> {
    /// The state the run ends in when `outcome` of the top-level `step` ends it, else `None` (a step inside a `do` never ends the run
    /// by itself: its `do` ends it).
    fn run_ends_after(&self, step: &TaskStep, outcome: &TaskOutcome) -> Option<crate::RunState> {
        if !self.plan.is_top_level(&step.id) {
            return None;
        }
        match outcome {
            TaskOutcome::Waiting(_) => Some(crate::RunState::Waiting),
            TaskOutcome::Refused(_) => Some(crate::RunState::Refused),
            TaskOutcome::Next(next) => {
                let next = match (next, &step.then) {
                    (Next::Continue, Some(then)) => then,
                    (other, _) => other,
                };
                let over = match next {
                    Next::End => true,
                    Next::Continue => self
                        .plan
                        .index_of(&step.id)
                        .and_then(|i| self.plan.top_from(i + 1))
                        .is_none(),
                    Next::Goto(id) => self.plan.index_of(id).is_none(),
                };
                over.then_some(crate::RunState::Done)
            }
        }
    }

    /// Runs one step: counts it against the budget, finds its task by key, runs it, notes the trace, applies the flow directive `then`.
    pub fn execute(&'a self, step: &'a TaskStep, run: &'a mut Run) -> Running<'a> {
        Box::pin(async move {
            if let Err(why) = run.enter(&step.id) {
                return TaskOutcome::Refused(why);
            }
            let Some(task) = self.tasks.get(&step.key) else {
                return TaskOutcome::bad("no object for this task key");
            };
            // the history is written BEFORE the step does anything (H9): a step whose start cannot be kept is not done
            if let Some((store, id)) = self.store {
                let started = crate::StepRecord::Started {
                    step: step.id.clone(),
                    key: step.key.clone(),
                };
                if let Err(why) = store.append(id, started).await {
                    return TaskOutcome::Refused(Box::new(why));
                }
            }
            run.begin_pass(&step.id);
            let outcome = task.run(step, &mut *run, self).await;
            run.trace.push(StepTrace {
                step: step.id.clone(),
                key: step.key.clone(),
                answer: run.answers.get(&step.id),
            });
            if let Some((store, id)) = self.store {
                let end = match &outcome {
                    TaskOutcome::Next(_) => crate::StepEnd::Continued,
                    TaskOutcome::Waiting(_) => crate::StepEnd::Waiting,
                    TaskOutcome::Refused(_) => crate::StepEnd::Refused,
                };
                let finished = crate::StepRecord::Finished {
                    step: step.id.clone(),
                    key: step.key.clone(),
                    end,
                    answer: run.answered_by(&step.id),
                    result: run.reported_by(&step.id),
                };
                // a TOP-LEVEL step that ends the run ends it in the SAME write as its finished record: no half-run
                let ends = self.run_ends_after(step, &outcome);
                let kept = match ends {
                    Some(state) => store.finish(id, finished, state).await,
                    None => store.append(id, finished).await,
                };
                if let Err(why) = kept {
                    return TaskOutcome::Refused(Box::new(why));
                }
                if let Some(state) = ends {
                    run.state_kept = Some(state);
                }
            }
            match (outcome, &step.then) {
                (TaskOutcome::Next(Next::Continue), Some(then)) => TaskOutcome::Next(then.clone()),
                (other, _) => other,
            }
        })
    }
}

/// Pattern: Interpreter – ONE object per task key of Serverless Workflow 1.0.3 (`call`, `do`, `switch` ...); its [`Keyed::key`] IS the
/// task key. A new key = a new object + one `register`; no existing file changes and there is no `match` over keys.
/// A task holds no state: everything that changes lives in the [`Run`].
pub trait Task: Keyed {
    /// Does what the key says for `step`, writing what it learned into `run`.
    ///
    /// Must not widen rights, must not pick a profile, must not act on an `Open` answer.
    fn run<'a>(&'a self, step: &'a TaskStep, run: &'a mut Run, world: &'a World<'a>)
    -> Running<'a>;
}
