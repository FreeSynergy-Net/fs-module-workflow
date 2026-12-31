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
    flow: Option<String>,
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
            flow: None,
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

    /// The caller starts this as a flow of `kind` (a landing, a library release): the plan check then holds it to the checks that kind requires.
    #[must_use]
    pub fn as_flow(mut self, kind: &str) -> Self {
        self.flow = Some(kind.to_owned());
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
        if let Err(refusal) = crate::run_inputs::check_inputs(plan, &run) {
            let (at, why) = *refusal;
            return refused(plan.name.clone(), Some(at), why, run);
        }
        let checked = match &self.flow {
            Some(kind) => self.tasks.check_for(plan, self.targets, kind),
            None => self.tasks.check(plan, self.targets),
        };
        if let Err(unknown) = checked {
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
