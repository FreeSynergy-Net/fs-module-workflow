//! Pattern: Interpreter – the task key `set`: keeps one typed value in the run's own context.

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::Keyed;

use crate::call_task::within_limits;
use crate::{Run, Running, StepResult, Task, TaskOutcome, World};
use fs_workflow::TaskStep;
use fs_workflow::{Next, SetValue};

/// Pattern: Interpreter – `set`. The value becomes the step's own result (`$context.<step>.<field>`), under the same result budgets as a
/// call (over a limit the step is refused, never truncated); a step that runs again replaces its own value only.
pub struct SetTask;

impl Keyed for SetTask {
    fn key(&self) -> &'static str {
        "set"
    }
}

impl Task for SetTask {
    fn run<'a>(
        &'a self,
        step: &'a TaskStep,
        run: &'a mut Run,
        _world: &'a World<'a>,
    ) -> Running<'a> {
        Box::pin(async move {
            let Some(part) = &step.set else {
                return TaskOutcome::bad("a set step names its field and value");
            };
            let value = match &part.value {
                SetValue::Literal(value) => value.clone(),
                SetValue::Context(reference) => {
                    let found = run
                        .results()
                        .of(reference.step())
                        .and_then(|result| result.get(reference.field()));
                    let Some(found) = found else {
                        return TaskOutcome::Refused(Box::new(Refusal::saying(
                            &kinds::BAD_ARGUMENTS,
                            &format!(
                                "step `{}` reported no field `{}` (yet)",
                                reference.step(),
                                reference.field().as_str()
                            ),
                        )));
                    };
                    found.clone()
                }
            };
            let Some(result) = StepResult::none().with(part.field.clone(), value) else {
                return TaskOutcome::bad("a set step cannot keep this field name");
            };
            if let Err(why) = within_limits(step, run, &result) {
                return TaskOutcome::Refused(Box::new(why));
            }
            run.note_result(step.id.clone(), result);
            TaskOutcome::Next(Next::Continue)
        })
    }
}
