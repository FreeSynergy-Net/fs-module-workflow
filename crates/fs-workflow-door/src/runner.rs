//! The real adapter of [`RunWorkflow`]: the door starts the run, the runner runs its plan.
//!
//! Pattern: Adapter – over `Ports::start_run` (the door: who may start, which profile, how deep) and the plan runner of
//! `fs-workflow-run`. The seat is the one the door stamped on the CONNECTION (this adapter is built per connection and holds it);
//! the profile comes from the workflow object; the caller names only the workflow and its input. It runs the same kit as the fake.

use std::rc::Rc;

use fs_kernel_interfaces::module::{Actor, Refusal};
use fs_kernel_interfaces::object::{Budget, Frame};
use fs_kernel_types::Utc;
use fs_kernel_types::{CheckedName, CommandWord};
use fs_rpc::{Ports, Seat};
use fs_workflow::Workflow;
use fs_workflow_client::{RunHandle, RunInput, RunReport, RunWorkflow, StartRequest};
use fs_workflow_run::{
    CallTargets, Plan, RunAbout, RunOutcome, Runner, TaskRegistry, WorkflowDigest, WorkflowSource,
};

use crate::fingerprint::fingerprint;
use crate::{
    RunLinks, StartAbout, StartGuards, WordOwners, bound_word_of, code_of, profile_of,
    subject_checked, subject_of,
};

/// One connection's way to run workflows through the door.
///
/// The fields are private and the value is made by [`DoorRunner::new`]: a new part of the wiring is then a change of one function, never a
/// break of every literal (A1, semver of 0.5.0).
pub struct DoorRunner<'a> {
    /// The door.
    ports: &'a Ports,
    /// The seat of this connection.
    seat: &'a Seat,
    /// The owners of the kinds workflows are bound on: the declaration of the module that owns a kind (its `human_only` facts
    /// decide who may start), from the host's installed sheets.
    owners: &'a dyn WordOwners,
    /// The workflow objects.
    source: &'a dyn WorkflowSource,
    /// The links of started runs (the host's).
    links: &'a dyn RunLinks,
    /// The task objects.
    tasks: &'a TaskRegistry,
    /// The call targets of the namespaces.
    targets: &'a CallTargets,
    /// The limits of a run's own plan.
    budget: Budget,
    /// What time it is (a port; the door takes the instant as an argument).
    now: &'a dyn Fn() -> Utc,
    /// The rules of a start that is about a repository; none = [`DoorRunner::run_about`] refuses every start (fail closed).
    guards: Option<&'a StartGuards<'a>>,
}

impl<'a> DoorRunner<'a> {
    /// The runner of one connection, wired whole: no half-wired runner exists.
    #[must_use]
    #[allow(clippy::too_many_arguments)] // one constructor for the whole wiring; a builder would allow a runner without its owners
    pub fn new(
        ports: &'a Ports,
        seat: &'a Seat,
        owners: &'a dyn WordOwners,
        source: &'a dyn WorkflowSource,
        links: &'a dyn RunLinks,
        tasks: &'a TaskRegistry,
        targets: &'a CallTargets,
        budget: Budget,
        now: &'a dyn Fn() -> Utc,
    ) -> Self {
        Self {
            ports,
            seat,
            owners,
            source,
            links,
            tasks,
            targets,
            budget,
            now,
            guards: None,
        }
    }

    /// The same runner with the rules of a start about a repository ([`DoorRunner::run_about`]).
    #[must_use]
    pub fn with_guards(mut self, guards: &'a StartGuards<'a>) -> Self {
        self.guards = Some(guards);
        self
    }
}

fn word(text: &str) -> CommandWord {
    CommandWord::parse(text).expect("a word")
}

fn refused(refusal: &Refusal) -> RunReport {
    RunReport::Refused {
        code: code_of(refusal),
        params: Vec::new(),
    }
}

impl DoorRunner<'_> {
    /// The workflow object and its profile, or the refusal as a report.
    async fn load(
        &self,
        request: &StartRequest,
    ) -> Result<(Workflow, fs_kernel_interfaces::object::ProfileRef), RunReport> {
        let workflow = match self.source.workflow(request.workflow()).await {
            Ok(Some(workflow)) => workflow,
            Ok(None) => {
                return Err(RunReport::Refused {
                    code: word("not-found"),
                    params: Vec::new(),
                });
            }
            Err(why) => return Err(refused(&why)),
        };
        let profile = profile_of(&workflow).map_err(|why| refused(&why))?;
        Ok((workflow, profile))
    }

    /// The start rule as word data: starting a workflow clears the command word it is bound on, for every seat. The word's own facts
    /// decide (`human_only` refuses a bot, the profile of a run's seat must list it); no seat class is named here.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    async fn clears_bound(&self, workflow: &Workflow) -> Result<(), Refusal> {
        let (key, declared) = bound_word_of(workflow, self.owners)?;
        self.ports
            .clears_declared(self.seat, declared, &key, (self.now)())
            .await
    }

    /// INTERIM: until the run's profile is proven a subset of the starter's rights (card at fs-rpc `start_run`), a ROOT
    /// seat that is not a person is refused here, as the door's own start refuses it. A run's seat (a child) is judged by the word and
    /// `run.start`. Delete this with the fs-rpc card.
    fn root_is_not_a_person(&self) -> bool {
        self.seat.run().is_none() && self.seat.context().actor() != Actor::Person
    }

    /// A handle given for a run inside a run is only believed when this connection IS a run's seat. The handle itself is NOT
    /// matched: it is a token of the client crate's own book, which the real door does not hold, so the seat's own run decides
    /// (the door judges the run lineage from the seat, never from a handle a caller holds).
    fn inside_without_a_run(&self, within: Option<&RunHandle>) -> bool {
        within.is_some() && self.seat.run().is_none()
    }
}

impl DoorRunner<'_> {
    /// Starts a run about a repository: the rules of [`StartGuards`] first (the commit text, the allowed digest, the subject, the
    /// consent), then the same start as [`RunWorkflow::run`]. Fail closed: a runner built without guards refuses (`no-start-rules`).
    pub async fn run_about(
        &self,
        request: &StartRequest,
        input: &RunInput,
        within: Option<&RunHandle>,
        about: &StartAbout,
    ) -> RunReport {
        let Some(guards) = self.guards else {
            return refused(&Refusal::forbidden("no-start-rules"));
        };
        let (workflow, _) = match self.load(request).await {
            Ok(loaded) => loaded,
            Err(report) => return report,
        };
        let Some(digest) = Plan::read(&workflow)
            .ok()
            .and_then(|plan| WorkflowDigest::of(&plan).ok())
        else {
            return refused(&Refusal::forbidden("digest-not-allowed"));
        };
        match guards
            .check(self.seat, request.workflow(), &digest, about)
            .await
        {
            Ok(checked) => self.start(request, input, within, checked).await,
            Err(why) => refused(&why),
        }
    }

    /// The start every run goes through: the door's own rules, then the plan runner, about what the checks of `about` allowed.
    async fn start(
        &self,
        request: &StartRequest,
        input: &RunInput,
        within: Option<&RunHandle>,
        about: RunAbout,
    ) -> RunReport {
        if self.inside_without_a_run(within) {
            return RunReport::Refused {
                code: word("unknown-run"),
                params: Vec::new(),
            };
        }
        if self.root_is_not_a_person() {
            return refused(&Refusal::forbidden("no-profile"));
        }
        let subject = match &about.subject {
            Some(checked) => match subject_checked(input, checked) {
                Ok(subject) => subject,
                Err(why) => return refused(&why),
            },
            None => subject_of(input),
        };
        let (workflow, profile) = match self.load(request).await {
            Ok(loaded) => loaded,
            Err(report) => return report,
        };
        if let Err(why) = self.clears_bound(&workflow).await {
            return refused(&why);
        }
        let frame = Frame::new(request.workflow().as_str(), &fingerprint(input));
        let run: Rc<fs_rpc::Run> = match self
            .ports
            .start_run(self.seat, profile, frame, (self.now)())
            .await
        {
            Ok(run) => run,
            Err(why) => return refused(&why),
        };
        let link = self.links.link(run);
        let report = Runner::new(
            self.tasks,
            self.targets,
            &*link,
            self.source,
            self.budget.clone(),
        )
        .started_about(about)
        .run_with(workflow.name(), subject)
        .await;
        match report.outcome {
            RunOutcome::Finished => RunReport::Done {
                result: None,
                code: word("done"),
            },
            RunOutcome::Waiting(_) => RunReport::Waiting {
                step: report
                    .trace
                    .last()
                    .and_then(|t| CommandWord::parse(t.step.as_str()).ok())
                    .unwrap_or_else(|| word("waiting")),
            },
            RunOutcome::Refused { why, .. } => refused(&why),
        }
    }
}

impl RunWorkflow for DoorRunner<'_> {
    async fn run(
        &self,
        request: &StartRequest,
        input: &RunInput,
        within: Option<&RunHandle>,
    ) -> RunReport {
        self.start(request, input, within, RunAbout::default())
            .await
    }

    async fn may_run(
        &self,
        request: &StartRequest,
        within: Option<&RunHandle>,
    ) -> Result<(), fs_workflow_client::Refused> {
        use fs_workflow_client::Refused;
        if self.inside_without_a_run(within) {
            return Err(Refused::Forbidden("unknown-run"));
        }
        if self.root_is_not_a_person() {
            return Err(Refused::Forbidden("no-profile"));
        }
        // The rule: `may_run` is for persons. It comes BEFORE the workflow is read, so a run seat cannot tell an unreadable workflow
        // from this refusal. The question is for a person's control. Every clearance the door answers for a RUN seat charges a step of that run's budget, so
        // asking it here and again in `run` would charge the pair twice; the seat of a run just starts the child and reads the refusal.
        // This refuses by itself, without asking the door, so a caller can never spend a run's steps by asking.
        if self.seat.run().is_some() {
            return Err(Refused::Forbidden("may-run-is-for-persons"));
        }
        let (workflow, _) = self
            .load(request)
            .await
            .map_err(|_| Refused::Forbidden("workflow-unreadable"))?;
        self.clears_bound(&workflow)
            .await
            .map_err(|_| Refused::Forbidden("word-not-cleared"))
    }
}
