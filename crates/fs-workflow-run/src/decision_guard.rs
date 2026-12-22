//! Pattern: Guard (checked at plan time) – a decision never falls through into the next command.

use fs_kernel_decision::Answer;
use fs_workflow::StepId;

use crate::{CallTargets, Plan, TaskStep, UnknownTask};

/// The step that runs right after `id` when it ends with `Continue`: the next member of its `do`, or the next top-level step.
fn following<'a>(plan: &'a Plan, id: &StepId) -> Option<&'a TaskStep> {
    if let Some(sequence) = plan.steps.iter().find(|s| s.body.contains(id)) {
        let place = sequence.body.iter().position(|b| b == id)?;
        return sequence.body.get(place + 1).and_then(|next| plan.get(next));
    }
    let place = plan.index_of(id)?;
    plan.top_from(place + 1).map(|i| &plan.steps[i])
}

/// Every call that asks a decision must be followed at once by a step with cases that reads its answer, for `yes`, `no` AND `open`
/// (an explicit branch each, so a default that ends the run is written, never assumed); its flow directive `then` must not jump away.
///
/// # Errors
/// [`UnknownTask::DecisionNotSwitched`] or [`UnknownTask::DecisionUncovered`] for the first decision call that is not guarded.
pub fn check(plan: &Plan, targets: &CallTargets) -> Result<(), UnknownTask> {
    for step in &plan.steps {
        let Some(call) = &step.call else { continue };
        if !targets.decides(call) {
            continue;
        }
        let guard =
            following(plan, &step.id).filter(|next| step.then.is_none() && !next.cases.is_empty());
        let Some(guard) = guard else {
            return Err(UnknownTask::DecisionNotSwitched {
                step: step.id.clone(),
            });
        };
        for answer in [Answer::Yes, Answer::No, Answer::Open] {
            if !guard
                .cases
                .iter()
                .any(|c| c.test.is_answer(&step.id, answer))
            {
                return Err(UnknownTask::DecisionUncovered {
                    step: step.id.clone(),
                    answer,
                });
            }
        }
    }
    Ok(())
}
