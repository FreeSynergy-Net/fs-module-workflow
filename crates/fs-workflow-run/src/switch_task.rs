//! Pattern: Interpreter – the task key `switch`: routes on the answer of an earlier step.

use fs_kernel_decision::{Answer, NeedKey, Needed, Pending};
use fs_kernel_interfaces::object::Keyed;

use crate::{Run, Running, Task, TaskOutcome, World};
use fs_workflow::TaskStep;

/// Pattern: Interpreter – `switch`. The first case whose step answered as the case says wins. `Open` never matches a `yes` case: when
/// no case matches and a read step is still `Open` the run WAITS; when none is open it is refused (no branch for this answer).
pub struct SwitchTask;

impl Keyed for SwitchTask {
    fn key(&self) -> &'static str {
        "switch"
    }
}

impl Task for SwitchTask {
    fn run<'a>(
        &'a self,
        step: &'a TaskStep,
        run: &'a mut Run,
        _world: &'a World<'a>,
    ) -> Running<'a> {
        Box::pin(async move {
            for case in &step.cases {
                match crate::holds(&case.test, run) {
                    Ok(true) => return TaskOutcome::Next(case.then.clone()),
                    Ok(false) => {}
                    Err(mismatch) => return TaskOutcome::bad(mismatch.saying()),
                }
            }
            if step
                .cases
                .iter()
                .flat_map(|c| c.test.answer_reads())
                .any(|of| run.answers.of(of) == Answer::Open)
            {
                return TaskOutcome::Waiting(Pending::missing(Needed::of(NeedKey::fixed(
                    "answer",
                ))));
            }
            TaskOutcome::bad("no case of this switch fits the answer")
        })
    }
}
