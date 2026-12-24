//! Pattern: Specification (checked at make time, again at load and at start) – the STRICT SHAPE of a workflow that stores a combined
//! operator or a guard (operator decision of 24.12.2026): read-only, no waiting, no loop, no nesting, a bounded size.
//!
//! A strict workflow is a short chain of questions: every `call` goes to a target that ASKS A DECISION (an operator), every
//! `switch` reads those answers, and every jump goes forward. Nothing here reads a record or the clock: it judges the plan and the
//! call targets as they are, so the same function answers at make time, at load and at start (one check, one code).
//!
//! A `switch` reads the answer of an earlier call; that its subject IS such an answer is NOT checked here: the guard tree type of
//! `fs-kernel-guard` checks it (card in the CHECKLIST of this repo and of the kernel guard).
//!
//! The rules that need a type of the guards wave (a positive base per branch, `at least k of n`, no `NOT`) are NOT here: they
//! belong to the guard tree type of `fs-kernel-guard`; this check never copies them (CHECKLIST, strict-shape card item 8).

use fs_kernel_types::CheckedName as _;
use fs_workflow::StepId;

use crate::{CallTargets, Next, Plan, TaskStep};

/// The ceiling in code for the steps of a strict workflow; data may only lower it, never raise it.
pub const STRICT_STEPS_CEILING: usize = 64;

/// Why a plan is not of the strict shape: the first step that breaks a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ShapeRefusal {
    /// The plan has no step: nothing is asked, so nothing could ever refuse (never a pass by emptiness).
    Empty,
    /// The plan has steps but no `call`: it would answer without asking any decision (a guard that always passes).
    NoDecision,
    /// More steps than the limit (the ceiling in code or the lower limit given).
    TooLarge {
        /// The limit that was crossed.
        limit: usize,
    },
    /// A step of a kind that is not allowed (`do` nests, `set` keeps a value of a run: both are refused).
    KindNotAllowed {
        /// The step.
        step: StepId,
    },
    /// A `call` to a target that does not ask a decision (a module command can write).
    NotAnOperator {
        /// The step.
        step: StepId,
    },
    /// A `then` or a case that goes back to this step or an earlier one: a loop.
    BackJump {
        /// The step that jumps.
        step: StepId,
    },
}

/// Whether the plan is of the strict shape.
///
/// `limit` may only LOWER [`STRICT_STEPS_CEILING`]; a value above it is cut to the ceiling, and `0` is not "unlimited" but "no step
/// allowed" (so every plan is refused).
///
/// # Errors
/// The first [`ShapeRefusal`] found, in step order.
pub fn check_strict(plan: &Plan, targets: &CallTargets, limit: usize) -> Result<(), ShapeRefusal> {
    let limit = limit.min(STRICT_STEPS_CEILING);
    if plan.steps.is_empty() {
        return Err(ShapeRefusal::Empty);
    }
    if plan.steps.len() > limit {
        return Err(ShapeRefusal::TooLarge { limit });
    }
    for (place, step) in plan.steps.iter().enumerate() {
        step_is_strict(plan, targets, place, step)?;
    }
    if plan.steps.iter().all(|step| step.key.as_str() != "call") {
        return Err(ShapeRefusal::NoDecision);
    }
    Ok(())
}

fn step_is_strict(
    plan: &Plan,
    targets: &CallTargets,
    place: usize,
    step: &TaskStep,
) -> Result<(), ShapeRefusal> {
    match step.key.as_str() {
        "call" => {
            let operator = step.call.as_ref().is_some_and(|call| targets.decides(call));
            if !operator {
                return Err(ShapeRefusal::NotAnOperator {
                    step: step.id.clone(),
                });
            }
        }
        "switch" => {}
        _ => {
            return Err(ShapeRefusal::KindNotAllowed {
                step: step.id.clone(),
            });
        }
    }
    let nexts = step.then.iter().chain(step.cases.iter().map(|c| &c.then));
    for next in nexts {
        if let Next::Goto(id) = next {
            // a target that is not in the plan is refused when the plan is read; here an unknown one counts as a back jump (fail closed)
            if plan.index_of(id).is_none_or(|target| target <= place) {
                return Err(ShapeRefusal::BackJump {
                    step: step.id.clone(),
                });
            }
        }
    }
    Ok(())
}
