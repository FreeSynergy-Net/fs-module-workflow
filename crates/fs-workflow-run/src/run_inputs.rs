//! Pattern: Guard – the arguments of the whole plan are resolved BEFORE the first step runs.

use fs_kernel_interfaces::module::{Refusal, kinds};

use crate::{Plan, Run};

/// The counter of a budget that limits how many input references one step may hold (a counter that is not listed allows none).
pub const REFERENCES: &str = "references";

/// Resolves every argument of the whole plan BEFORE the first step runs: a missing input field or a forbidden reference refuses the
/// run at once, so no step has written when step 4 would have found out. The values are not kept; the run reads them again at its step.
pub(crate) fn check_inputs(
    plan: &Plan,
    run: &Run,
) -> Result<(), Box<(fs_workflow::StepId, Refusal)>> {
    let from = run.sources();
    let dominators = crate::Dominators::of(plan);
    for (at, step) in plan.steps.iter().enumerate() {
        let references = u64::try_from(
            step.with
                .iter()
                .map(fs_workflow::Arg::references)
                .sum::<usize>(),
        )
        .unwrap_or(u64::MAX);
        if references > run.budget.limit(REFERENCES) {
            return Err(Box::new((
                step.id.clone(),
                Refusal::saying(
                    &kinds::FORBIDDEN,
                    "the step holds more input references than the run may",
                ),
            )));
        }
        // the field tests of one case are a budget counter, judged before step one: an over-budget plan runs nothing
        if step
            .cases
            .iter()
            .any(|c| c.test.terms() > run.budget.limit(crate::TEST_TERMS))
        {
            return Err(Box::new((
                step.id.clone(),
                Refusal::saying(
                    &kinds::FORBIDDEN,
                    "a switch case holds more field tests than the run may",
                ),
            )));
        }
        // a field test of a `switch` reads a result like a `with` does: the same start check
        for read in step
            .cases
            .iter()
            .flat_map(|c| c.test.field_reads())
            .chain(step.set.as_ref().and_then(fs_workflow::SetPart::reads))
        {
            let ok = plan
                .index_of(read)
                .is_some_and(|from_step| dominators.before(from_step, at));
            if !ok {
                return Err(Box::new((
                    step.id.clone(),
                    Refusal::saying(
                        &kinds::BAD_ARGUMENTS,
                        &format!(
                            "step `{read}` does not always run before step `{}`",
                            step.id
                        ),
                    ),
                )));
            }
        }
        for arg in &step.with {
            if let Some(read) = arg.context_step() {
                // a result can only be read from a step that ran before on EVERY path (R1); it cannot be resolved yet
                let ok = plan
                    .index_of(read)
                    .is_some_and(|from_step| dominators.before(from_step, at));
                if !ok {
                    return Err(Box::new((
                        step.id.clone(),
                        Refusal::saying(
                            &kinds::BAD_ARGUMENTS,
                            &format!(
                                "step `{read}` does not always run before step `{}`",
                                step.id
                            ),
                        ),
                    )));
                }
                continue;
            }
            crate::resolve(arg, &from).map_err(|why| Box::new((step.id.clone(), why)))?;
        }
    }
    Ok(())
}
