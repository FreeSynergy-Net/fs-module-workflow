//! The real adapter of [`RunWorkflow`]: the door starts the run, the runner runs its plan.
//!
//! Pattern: Adapter – over `Ports::start_run` (the door: who may start, which profile, how deep) and the plan runner of
//! `fs-workflow-run`. The seat is the one the door stamped on the CONNECTION (this adapter is built per connection and holds it);
//! the profile comes from the workflow object; the caller names only the workflow and its input. It runs the same kit as the fake.

use std::rc::Rc;

use fs_interfaces::module::{Actor, Refusal};
use fs_interfaces::object::{Budget, Frame};
use fs_kernel_types::{CheckedName, CommandWord};
use fs_rpc::{Ports, START_COMMAND, Seat};
use fs_types::Utc;
use fs_workflow::Workflow;
use fs_workflow_client::{RunHandle, RunInput, RunReport, RunWorkflow, StartRequest};
use fs_workflow_run::{CallTargets, RunOutcome, Runner, TaskRegistry, WorkflowSource};

use crate::{RunLinks, code_of, profile_of, subject_of};

/// One connection's way to run workflows through the door.
pub struct DoorRunner<'a> {
    /// The door.
    pub ports: &'a Ports,
    /// The seat of this connection.
    pub seat: &'a Seat,
    /// The workflow objects.
    pub source: &'a dyn WorkflowSource,
    /// The links of started runs (the host's).
    pub links: &'a dyn RunLinks,
    /// The task objects.
    pub tasks: &'a TaskRegistry,
    /// The call targets of the namespaces.
    pub targets: &'a CallTargets,
    /// The limits of a run's own plan.
    pub budget: Budget,
    /// What time it is (a port; the door takes the instant as an argument).
    pub now: &'a dyn Fn() -> Utc,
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

/// The fingerprint of an input for the loop guard of the trail: FNV-1a over the canonical text, hex (equal input = equal text).
fn fingerprint(input: &RunInput) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for (name, value) in input.fields() {
        feed(name.as_str().as_bytes());
        feed(format!("{value:?}").as_bytes());
    }
    for (name, id) in input.refs() {
        feed(name.as_str().as_bytes());
        feed(&id.0);
    }
    format!("{hash:016x}")
}

impl DoorRunner<'_> {
    /// The workflow object and its profile, or the refusal as a report.
    async fn load(
        &self,
        request: &StartRequest,
    ) -> Result<(Workflow, fs_interfaces::object::ProfileRef), RunReport> {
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

    /// A handle given for a run inside a run is only believed when this connection IS a run's seat: the client's handle is a
    /// door-made token that the real door does not hold, so what counts is the seat's own run.
    fn inside_without_a_run(&self, within: Option<&RunHandle>) -> bool {
        within.is_some() && self.seat.run().is_none()
    }
}

impl RunWorkflow for DoorRunner<'_> {
    async fn run(
        &self,
        request: &StartRequest,
        input: &RunInput,
        within: Option<&RunHandle>,
    ) -> RunReport {
        if self.inside_without_a_run(within) {
            return RunReport::Refused {
                code: word("unknown-run"),
                params: Vec::new(),
            };
        }
        let (workflow, profile) = match self.load(request).await {
            Ok(loaded) => loaded,
            Err(report) => return report,
        };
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
        .run_with(workflow.name(), subject_of(input))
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

    async fn may_run(
        &self,
        request: &StartRequest,
        within: Option<&RunHandle>,
    ) -> Result<(), fs_workflow_client::Refused> {
        use fs_workflow_client::Refused;
        if self.inside_without_a_run(within) {
            return Err(Refused::Forbidden("unknown-run"));
        }
        self.load(request)
            .await
            .map_err(|_| Refused::Forbidden("workflow-unreadable"))?;
        if self.seat.run().is_some() {
            return self
                .ports
                .clears(self.seat, START_COMMAND, (self.now)())
                .await
                .map_err(|_| Refused::Forbidden("run-start-not-listed"));
        }
        if self.seat.context().actor() == Actor::Person {
            Ok(())
        } else {
            Err(Refused::Forbidden("no-profile"))
        }
    }
}
