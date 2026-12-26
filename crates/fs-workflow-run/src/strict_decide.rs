//! Pattern: Interpreter (of a plan that passed [`check_strict`]) – the verdict of a strict workflow, which is a stored guard or a combined
//! operator: the chain of operator calls and switches is run once, forward only, and the verdict is the answer of the LAST call on the
//! path that was taken.
//!
//! This is not a run in the sense of the door: it has no seat, no profile and no budget of a person, and its link refuses everything, so
//! nothing it reads can write. It uses the same steps as a run (`call`, `switch`), so there is one reading of a step and no second
//! interpreter. Fail closed: a plan that is not of the strict shape is refused as a whole and never run partly; a call that is refused,
//! a switch that no case fits or a step that cannot run is a refusal and never a pass; only an answer `Yes` of the last call passes.

use fs_kernel_decision::Answer;
use fs_kernel_interfaces::module::{Applied, Page, PageQuery, Refusal, kinds};
use fs_kernel_interfaces::object::{
    Budget, Command, Dispatch, KindName, Node, Reply, STEPS, TreeAsk,
};
use fs_kernel_types::WorkflowName;
use fs_workflow::{StepId, Workflow};

use crate::{
    CallTargets, Reading, RunOutcome, Runner, STRICT_STEPS_CEILING, ShapeRefusal, TaskRegistry,
    WorkflowSource, check_strict,
};
use fs_workflow::Plan;

/// The verdict of a strict workflow: the answer of the last call on the path, and the step that gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    /// The answer of that call (`Yes`, `No` or `Open`).
    pub answer: Answer,
    /// The call that gave it.
    pub by: StepId,
}

/// Why no verdict was made: nothing here is ever a pass.
#[derive(Debug)]
#[non_exhaustive]
pub enum NoVerdict {
    /// The plan is not of the strict shape (checked again here, at load and at start: ONE check).
    Shape(ShapeRefusal),
    /// The run of the steps ended in a refusal (a call was refused, no case of a switch fits, a step could not run).
    Refused {
        /// The step that was refused (none when nothing ran).
        at: Option<StepId>,
        /// Why.
        why: Box<Refusal>,
    },
}

/// A link that serves nothing: a strict plan calls operators only, and an operator needs no link.
struct NoLink;

impl Dispatch for NoLink {
    fn send(&self, _: Command) -> Reply<'_, Applied> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "strict-no-link")) })
    }

    fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "strict-no-link")) })
    }

    fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "strict-no-link")) })
    }
}

/// A source that knows no workflow: a strict plan is given whole and calls no other workflow.
struct NoWorkflows;

impl WorkflowSource for NoWorkflows {
    fn workflow<'a>(&'a self, _: &'a WorkflowName) -> Reading<'a, Option<Workflow>> {
        Box::pin(async { Ok(None) })
    }
}

/// The verdict of `plan`, asked of the operators in `targets`; `limit` may only lower [`STRICT_STEPS_CEILING`].
///
/// # Errors
/// [`NoVerdict::Shape`]: the plan is not of the strict shape; [`NoVerdict::Refused`]: the steps ended in a refusal.
pub async fn decide_strict(
    plan: &Plan,
    targets: &CallTargets,
    limit: usize,
) -> Result<Decision, NoVerdict> {
    check_strict(plan, targets, limit).map_err(NoVerdict::Shape)?;
    let tasks = TaskRegistry::standard();
    let budget = Budget::of([(
        STEPS,
        u64::try_from(limit.min(STRICT_STEPS_CEILING)).unwrap_or(0),
    )]);
    let report = Runner::new(&tasks, targets, &NoLink, &NoWorkflows, budget)
        .run_plan(plan)
        .await;
    match report.outcome {
        RunOutcome::Refused { at, why } => return Err(NoVerdict::Refused { at, why }),
        // a strict guard never pauses: waiting is no verdict
        RunOutcome::Waiting(_) => {
            return Err(NoVerdict::Refused {
                at: report.trace.last().map(|t| t.step.clone()),
                why: Box::new(Refusal::saying(&kinds::UNSUPPORTED, "strict-waits")),
            });
        }
        RunOutcome::Finished => {}
    }
    // the answer of the last step that asked one, on the path that was taken
    report
        .trace
        .iter()
        .rev()
        .find_map(|t| {
            t.answer.map(|answer| Decision {
                answer,
                by: t.step.clone(),
            })
        })
        .ok_or_else(|| NoVerdict::Refused {
            at: None,
            why: Box::new(Refusal::saying(&kinds::UNSUPPORTED, "strict-no-answer")),
        })
}
