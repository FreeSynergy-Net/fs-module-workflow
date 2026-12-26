//! Pattern: Adapter – a workflow record read as the runner's plan: its steps, the binding keys and the target of every `then`.
//!
//! The plan types ([`fs_workflow::Plan`], [`fs_workflow::TaskStep`], [`fs_workflow::PlanBinding`]) live in `fs-workflow`; what only the
//! run knows (its refusals, [`UnknownTask`]) is decided here.

use fs_kernel_types::CheckedName as _;
use fs_workflow::{Next, Plan, PlanBinding, TaskStep, Workflow};

use crate::UnknownTask;

/// Reads the step of a workflow record. The parts the standard `Step` has no field for (arguments, `do` members, `switch` cases,
/// `then`) are the typed fields of the step; nothing is read from its raw text.
///
/// # Errors
/// [`UnknownTask::Foreign`] when the step has no known task key: its source is kept, never run. [`UnknownTask::BadPart`] when a
/// part does not read as its closed shape.
pub fn read_step(step: &fs_workflow::Step) -> Result<TaskStep, UnknownTask> {
    let key = step
        .kind_word
        .clone()
        .ok_or_else(|| UnknownTask::Foreign(step.id().clone()))?;
    // a part the importer could not read as its closed shape is never guessed here: the workflow is imported again (one read path)
    if let Some(part) = step.unread_parts.first() {
        return Err(UnknownTask::Unread {
            step: step.id().clone(),
            part: part.clone(),
        });
    }
    // a `set` part belongs to a `set` step only, and a `set` step has one (A2 K2): never silently ignored
    if step.set.is_some() != (key.as_str() == "set") {
        return Err(UnknownTask::BadPart {
            step: step.id().clone(),
            part: "set",
        });
    }
    let mut taken = TaskStep::bare(step.id().clone(), key.as_str());
    taken.call.clone_from(&step.call);
    taken.with.clone_from(&step.with);
    taken.body.clone_from(&step.body);
    taken.cases.clone_from(&step.cases);
    taken.set.clone_from(&step.set);
    taken.then.clone_from(&step.then);
    Ok(taken)
}

/// Reads every step of a record.
///
/// # Errors
/// The first step with no known key ([`UnknownTask::Foreign`]), a binding key that does not read, a `then` to a step the plan does not have.
pub fn read_plan(workflow: &Workflow) -> Result<Plan, UnknownTask> {
    let steps = workflow
        .steps()
        .iter()
        .map(read_step)
        .collect::<Result<Vec<_>, _>>()?;
    crate::binding::check_binding_keys(workflow).map_err(|key| UnknownTask::BadBinding { key })?;
    let mut plan = Plan::new(workflow.name().clone(), steps);
    plan.binding = PlanBinding::of(workflow);
    goto_targets_exist(&plan)?;
    Ok(plan)
}

/// Card N1 (Advisor1): a `Goto` to an id that is not a step of the plan would end the run as Done, so a typo became success.
/// Every `then` of a step and of a case names a step of this plan, else the plan is refused at read time.
fn goto_targets_exist(plan: &Plan) -> Result<(), UnknownTask> {
    for step in &plan.steps {
        let targets = step
            .then
            .iter()
            .chain(step.cases.iter().map(|case| &case.then));
        for next in targets {
            if let Next::Goto(id) = next
                && plan.index_of(id).is_none()
            {
                return Err(UnknownTask::BadPart {
                    step: step.id.clone(),
                    part: "then",
                });
            }
        }
    }
    Ok(())
}
