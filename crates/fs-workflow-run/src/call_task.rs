//! Pattern: Interpreter – the task key `call`: asks a call target under the caller's own link.

use fs_kernel_decision::Answer;
use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::Keyed;

use crate::{
    RESULT_FIELD_BYTES, RESULT_FIELDS, RESULT_RUN_BYTES, Run, Running, StepResult, Task,
    TaskOutcome, World,
};
use fs_workflow::Next;
use fs_workflow::TaskStep;

/// Pattern: Interpreter – `call`. A refusal stops the run; `Open` waits and the action is NOT done; `Yes` and `No` are noted so a
/// later `switch` can route on them.
pub struct CallTask;

impl Keyed for CallTask {
    fn key(&self) -> &'static str {
        "call"
    }
}

impl Task for CallTask {
    fn run<'a>(
        &'a self,
        step: &'a TaskStep,
        run: &'a mut Run,
        world: &'a World<'a>,
    ) -> Running<'a> {
        Box::pin(async move {
            let Some(call) = &step.call else {
                return TaskOutcome::bad("a call step names its call");
            };
            let target = match world.targets.of(call) {
                Ok(target) => target,
                Err(why) => return TaskOutcome::Refused(Box::new(why)),
            };
            let from = run.sources();
            let mut own = Vec::with_capacity(step.with.len());
            for arg in &step.with {
                match crate::resolve(arg, &from) {
                    Ok(value) => own.push(value),
                    Err(why) => return TaskOutcome::Refused(Box::new(why)),
                }
            }
            let with = run.input().merged_with(&own);
            match target.call(call, &with, world.link).await {
                Err(why) => TaskOutcome::Refused(Box::new(why)),
                Ok(called) => {
                    run.note_answer(step.id.clone(), called.answer);
                    if called.answer != Answer::Open {
                        // an `Open` step has no result yet (R4): reading it refuses until it is settled
                        if let Err(why) = within_limits(step, run, &called.result) {
                            return TaskOutcome::Refused(Box::new(why));
                        }
                        run.note_result(step.id.clone(), called.result.clone());
                    }
                    let pending = called.pending();
                    run.applied.extend(called.applied);
                    match called.answer {
                        Answer::Open => TaskOutcome::Waiting(pending),
                        Answer::Yes | Answer::No => TaskOutcome::Next(Next::Continue),
                    }
                }
            }
        })
    }
}

/// The limits on what a step may report (M-d): budget counters, a counter that is not listed allows none; over a limit the step is
/// refused, never truncated, and the message names the step, never a value.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub(crate) fn within_limits(
    step: &TaskStep,
    run: &Run,
    result: &StepResult,
) -> Result<(), Refusal> {
    if result.is_empty() {
        return Ok(());
    }
    let over = |what: &str| {
        Refusal::saying(
            &kinds::FORBIDDEN,
            &format!("step `{}` reported {what} than the run may keep", step.id),
        )
    };
    let fields = u64::try_from(result.len()).unwrap_or(u64::MAX);
    if fields > run.budget.limit(RESULT_FIELDS) {
        return Err(over("more fields"));
    }
    if result.widest() > run.budget.limit(RESULT_FIELD_BYTES) {
        return Err(over("a longer field"));
    }
    // a step that runs again REPLACES its result: only the other steps' live bytes count (A3 card, 22.12.)
    let replaced = run.results().of(&step.id).map_or(0, StepResult::bytes);
    let others = run.results().bytes().saturating_sub(replaced);
    if others.saturating_add(result.bytes()) > run.budget.limit(RESULT_RUN_BYTES) {
        return Err(over("more bytes"));
    }
    Ok(())
}
