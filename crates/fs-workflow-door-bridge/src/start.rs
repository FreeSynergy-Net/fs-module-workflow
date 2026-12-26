//! Pattern: Adapter – the Act path's two remaining ports over the runner: the declared inputs of a workflow come from its plan, and a
//! start is a run of that plan for the principal of the verified call.

use fs_core_command::{ParamName, WorkflowName};
use fs_core_door_client::Verified;
use fs_core_value::ObjectId;
use fs_workflow_act::{ActStart, DeclaredInput, SUBJECT};
use fs_workflow_act_handler::{StartRefused as Refused, Starter, Workflows};
use fs_workflow_runner::{ArgSource, CommandDeclarations, RunLog, RunPlan, Runner, Wire};

use crate::Ordered;

/// The plans of the workflows this host knows (the plan reader fills it; here it is only asked).
pub trait Plans {
    /// The plan of a workflow, or `None`.
    fn plan(&self, name: &WorkflowName) -> Option<RunPlan>;
}

/// The declared inputs of a workflow, read from its plan: every input a step uses is required, and so is the subject when a step
/// uses it.
pub struct PlanInputs<P>(pub P);

impl<P: Plans> Workflows for PlanInputs<P> {
    fn declared_inputs(&self, name: &WorkflowName) -> Option<Vec<DeclaredInput>> {
        let plan = self.0.plan(name)?;
        let mut declared: Vec<DeclaredInput> = Vec::new();
        for step in plan.steps() {
            for (_, source) in &step.args {
                let wanted = match source {
                    ArgSource::Literal(_) => continue,
                    ArgSource::Input(input) => input.clone(),
                    ArgSource::Subject => ParamName::parse(SUBJECT).expect("the subject name"),
                };
                if !declared.iter().any(|known| known.name == wanted) {
                    declared.push(DeclaredInput::required(wanted));
                }
            }
        }
        Some(declared)
    }
}

/// Starts a run of the plan of the named workflow, ordered by the principal of the verified call.
pub struct RunStart<'a, P, W, L, D> {
    plans: P,
    runner: &'a Runner<W, L, D>,
}

impl<'a, P, W, L, D> RunStart<'a, P, W, L, D> {
    /// A starter over the plans and the runner.
    #[must_use]
    pub const fn new(plans: P, runner: &'a Runner<W, L, D>) -> Self {
        Self { plans, runner }
    }
}

impl<P: Plans, W: Wire, L: RunLog, D: CommandDeclarations> Starter<Verified>
    for RunStart<'_, P, W, L, D>
{
    fn start(&self, by: &Verified, what: &ActStart) -> Result<ObjectId, Refused> {
        let plan = self
            .plans
            .plan(&what.workflow)
            .ok_or(Refused("workflow-missing"))?;
        self.runner
            .run(&Ordered(by), &plan, what)
            .map(|report| report.run)
            .map_err(|refused| Refused(refused.code()))
    }
}
