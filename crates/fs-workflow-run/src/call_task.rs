//! Pattern: Interpreter – the task key `call`: asks a call target under the caller's own link.

use fs_interfaces::object::Keyed;
use fs_kernel_decision::Answer;

use crate::{Next, Run, Running, Task, TaskOutcome, TaskStep, World};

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
                match arg.resolve(&from) {
                    Ok(value) => own.push(value),
                    Err(why) => return TaskOutcome::Refused(Box::new(why)),
                }
            }
            let with = run.input().merged_with(&own);
            match target.call(call, &with, world.link).await {
                Err(why) => TaskOutcome::Refused(Box::new(why)),
                Ok(called) => {
                    run.answers.note(step.id.clone(), called.answer);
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
