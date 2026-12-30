//! Pattern: Facade over the Interpreter – the one object a component or a host starts a workflow through.

use fs_kernel_interfaces::module::{Initiator, Refusal, kinds};
use fs_kernel_interfaces::object::{Budget, Dispatch, ProfileRef, Trail};
use fs_kernel_types::WorkflowName;

use crate::{
    CallTargets, Plan, Run, RunOutcome, RunReport, Subject, TaskOutcome, TaskRegistry, UnknownTask,
    WorkflowSource, World,
};

/// Pattern: Facade – runs a chosen workflow under the caller's own link. It holds no rights: what it sends, the door judges.
/// Which workflow runs for a word is not decided here: the name comes from `offers()` of the resolved kind.
pub struct Runner<'a> {
    tasks: &'a TaskRegistry,
    targets: &'a CallTargets,
    link: &'a dyn Dispatch,
    source: &'a dyn WorkflowSource,
    budget: Budget,
    initiator: Option<Initiator>,
    store: Option<(&'a dyn crate::RunStore, ProfileRef)>,
    about: crate::RunAbout,
}

impl<'a> Runner<'a> {
    /// A runner over the caller's link, the registries and the source of workflow records, with the limits of its runs.
    #[must_use]
    pub fn new(
        tasks: &'a TaskRegistry,
        targets: &'a CallTargets,
        link: &'a dyn Dispatch,
        source: &'a dyn WorkflowSource,
        budget: Budget,
    ) -> Self {
        Self {
            tasks,
            targets,
            link,
            source,
            budget,
            initiator: None,
            store: None,
            about: crate::RunAbout::default(),
        }
    }

    /// The same runner for runs started by `initiator` (the host hands in what the door stamped; a runner nobody told refuses every input reference).
    #[must_use]
    pub fn started_by(mut self, initiator: Initiator) -> Self {
        self.initiator = Some(initiator);
        self
    }

    /// The same runner, keeping the history of every run in `store`, started under the permit profile `profile` (the digest of the plan is made here, never given) (a record before and after each step, the state of the run).
    #[must_use]
    pub fn with_store(mut self, store: &'a dyn crate::RunStore, profile: ProfileRef) -> Self {
        self.store = Some((store, profile));
        self
    }

    /// The same runner for runs about `about` (the subject, the consent and the commit the start was checked with): the origin of the
    /// run it keeps names them.
    #[must_use]
    pub fn started_about(mut self, about: crate::RunAbout) -> Self {
        self.about = about;
        self
    }

    /// Runs the workflow `name`: reads its record, then [`Runner::run_plan`]. A missing or unreadable record is a refused run.
    pub async fn run(&self, name: &WorkflowName) -> RunReport {
        self.run_with(name, Subject::none()).await
    }

    /// As [`Runner::run`], about `subject`: the record and fields the data workflow acts on.
    pub async fn run_with(&self, name: &WorkflowName, subject: Subject) -> RunReport {
        let plan = match self.source.workflow(name).await {
            Ok(Some(workflow)) => Plan::read(&workflow).map_err(|unknown| not_runnable(&unknown)),
            Ok(None) => Err(Refusal::saying(&kinds::NOT_FOUND, "no such workflow")),
            Err(why) => Err(why),
        };
        match plan {
            Ok(plan) => self.run_plan_with(&plan, subject).await,
            Err(why) => refused(name.clone(), None, why, self.empty_run_of(name)),
        }
    }

    fn empty_run_of(&self, name: &WorkflowName) -> Run {
        Run::begin(name.clone(), self.budget.clone(), Trail::default())
    }

    /// Runs a plan. A plan with a step the registries cannot run is refused BEFORE the first step.
    pub async fn run_plan(&self, plan: &Plan) -> RunReport {
        self.run_plan_with(plan, Subject::none()).await
    }

    /// As [`Runner::run_plan`], about `subject`.
    pub async fn run_plan_with(&self, plan: &Plan, subject: Subject) -> RunReport {
        if self.about.plan_changed(plan) {
            let why = Refusal::saying(&kinds::FORBIDDEN, "workflow-changed");
            return refused(plan.name.clone(), None, why, self.empty_run_of(&plan.name));
        }
        let mut run = self.empty_run_of(&plan.name).about(subject);
        if let Some(initiator) = self.initiator {
            run = run.started_by(initiator);
        }
        if let Err(refusal) = check_inputs(plan, &run) {
            let (at, why) = *refusal;
            return refused(plan.name.clone(), Some(at), why, run);
        }
        if let Err(unknown) = self.tasks.check(plan, self.targets) {
            let at = unknown.step().cloned();
            return refused(plan.name.clone(), at, not_runnable(&unknown), run);
        }
        let stored = match &self.store {
            Some((store, profile)) => {
                let Ok(digest) = crate::WorkflowDigest::of(plan) else {
                    let why = Refusal::saying(
                        &kinds::BAD_ARGUMENTS,
                        "the workflow has a value of a kind this version cannot fingerprint",
                    );
                    return refused(plan.name.clone(), None, why, run);
                };
                let origin = crate::RunOrigin::new(digest, profile.clone()).with_about(&self.about);
                match store.begin(&plan.name, origin).await {
                    Ok(id) => Some((*store, id)),
                    Err(why) => return refused(plan.name.clone(), None, why, run),
                }
            }
            None => None,
        };
        let world = World {
            link: self.link,
            targets: self.targets,
            tasks: self.tasks,
            plan,
            store: stored.as_ref().map(|(store, id)| (*store, id)),
        };
        let mut place = plan.top_from(0);
        let outcome = loop {
            let Some(i) = place else {
                break RunOutcome::Finished;
            };
            let step = &plan.steps[i];
            match world.execute(step, &mut run).await {
                TaskOutcome::Next(fs_workflow::Next::Continue) => place = plan.top_from(i + 1),
                TaskOutcome::Next(fs_workflow::Next::Goto(id)) => place = plan.index_of(&id),
                TaskOutcome::Next(fs_workflow::Next::End) => break RunOutcome::Finished,
                TaskOutcome::Waiting(pending) => break RunOutcome::Waiting(pending),
                TaskOutcome::Refused(why) => {
                    break RunOutcome::Refused {
                        at: run.reached().cloned(),
                        why,
                    };
                }
            }
        };
        // the end of the run is kept too: waiting / done / refused (a state that cannot be kept refuses the run, honestly)
        let outcome = match (&stored, outcome) {
            (Some((store, id)), outcome) => {
                let state = match &outcome {
                    RunOutcome::Finished => crate::RunState::Done,
                    RunOutcome::Waiting(_) => crate::RunState::Waiting,
                    RunOutcome::Refused { .. } => crate::RunState::Refused,
                };
                let moved = if run.state_kept == Some(state) {
                    Ok(())
                } else {
                    store.move_to(id, state).await
                };
                match moved {
                    Ok(()) => outcome,
                    Err(why) => RunOutcome::Refused {
                        at: run.reached().cloned(),
                        why: Box::new(why),
                    },
                }
            }
            (None, outcome) => outcome,
        };
        RunReport {
            workflow: plan.name.clone(),
            outcome,
            trace: run.trace,
            applied: run.applied,
        }
    }
}

fn not_runnable(_unknown: &UnknownTask) -> Refusal {
    Refusal::saying(
        &kinds::BAD_ARGUMENTS,
        "the workflow has a step that cannot run",
    )
}

fn refused(
    workflow: WorkflowName,
    at: Option<fs_workflow::StepId>,
    why: Refusal,
    run: Run,
) -> RunReport {
    RunReport {
        workflow,
        outcome: RunOutcome::Refused {
            at,
            why: Box::new(why),
        },
        trace: run.trace,
        applied: run.applied,
    }
}

/// The counter of a budget that limits how many input references one step may hold (a counter that is not listed allows none).
pub const REFERENCES: &str = "references";

/// Resolves every argument of the whole plan BEFORE the first step runs: a missing input field or a forbidden reference refuses the
/// run at once, so no step has written when step 4 would have found out. The values are not kept; the run reads them again at its step.
fn check_inputs(plan: &Plan, run: &Run) -> Result<(), Box<(fs_workflow::StepId, Refusal)>> {
    let from = run.sources();
    let dominators = crate::Dominators::of(plan);
    for (at, step) in plan.steps.iter().enumerate() {
        let references = u64::try_from(
            step.with
                .iter()
                .map(fs_workflow::Arg::references)
                .sum::<usize>(),
        )
        .unwrap_or(u64::MAX);
        if references > run.budget.limit(REFERENCES) {
            return Err(Box::new((
                step.id.clone(),
                Refusal::saying(
                    &kinds::FORBIDDEN,
                    "the step holds more input references than the run may",
                ),
            )));
        }
        // the field tests of one case are a budget counter, judged before step one (A4 K1): an over-budget plan runs nothing
        if step
            .cases
            .iter()
            .any(|c| c.test.terms() > run.budget.limit(crate::TEST_TERMS))
        {
            return Err(Box::new((
                step.id.clone(),
                Refusal::saying(
                    &kinds::FORBIDDEN,
                    "a switch case holds more field tests than the run may",
                ),
            )));
        }
        // a field test of a `switch` reads a result like a `with` does: the same start check (R1, A2 M2)
        for read in step
            .cases
            .iter()
            .flat_map(|c| c.test.field_reads())
            .chain(step.set.as_ref().and_then(fs_workflow::SetPart::reads))
        {
            let ok = plan
                .index_of(read)
                .is_some_and(|from_step| dominators.before(from_step, at));
            if !ok {
                return Err(Box::new((
                    step.id.clone(),
                    Refusal::saying(
                        &kinds::BAD_ARGUMENTS,
                        &format!(
                            "step `{read}` does not always run before step `{}`",
                            step.id
                        ),
                    ),
                )));
            }
        }
        for arg in &step.with {
            if let Some(read) = arg.context_step() {
                // a result can only be read from a step that ran before on EVERY path (R1); it cannot be resolved yet
                let ok = plan
                    .index_of(read)
                    .is_some_and(|from_step| dominators.before(from_step, at));
                if !ok {
                    return Err(Box::new((
                        step.id.clone(),
                        Refusal::saying(
                            &kinds::BAD_ARGUMENTS,
                            &format!(
                                "step `{read}` does not always run before step `{}`",
                                step.id
                            ),
                        ),
                    )));
                }
                continue;
            }
            crate::resolve(arg, &from).map_err(|why| Box::new((step.id.clone(), why)))?;
        }
    }
    Ok(())
}
