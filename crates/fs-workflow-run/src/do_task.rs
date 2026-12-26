//! Pattern: Interpreter – the task key `do`: runs its steps in order.

use fs_kernel_interfaces::object::Keyed;

use crate::{Run, Running, Task, TaskOutcome, World};
use fs_workflow::Next;
use fs_workflow::TaskStep;

/// Pattern: Interpreter – `do`. Runs the body steps in order and stops at the first step that is refused, waits, or leaves the
/// sequence (`Goto`, `End`).
pub struct DoTask;

impl Keyed for DoTask {
    fn key(&self) -> &'static str {
        "do"
    }
}

impl Task for DoTask {
    fn run<'a>(
        &'a self,
        step: &'a TaskStep,
        run: &'a mut Run,
        world: &'a World<'a>,
    ) -> Running<'a> {
        Box::pin(async move {
            for id in &step.body {
                let Some(inner) = world.plan.get(id) else {
                    return TaskOutcome::bad("a do names a step that is not in the plan");
                };
                match world.execute(inner, &mut *run).await {
                    TaskOutcome::Next(Next::Continue) => {}
                    other => return other,
                }
            }
            TaskOutcome::Next(Next::Continue)
        })
    }
}
