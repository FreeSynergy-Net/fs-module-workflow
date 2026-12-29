//! Pattern: Specification – the plan check of the initiator kind: which plans an AI seat or a bot may start.
//!
//! One pure function over a plan and the declarations; it reads nothing else and writes nothing. It runs before the run header is
//! written, so a refused plan leaves no run behind. A person is never refused here: their yes to a human-only step is asked by the
//! `confirm` step of the flow, not by a flag of the start. For an AI seat the WHOLE plan is checked before anything is written, so a
//! human-only word in the middle refuses it as surely as one at the first step.

use fs_core_value::CommandWord;

use crate::{CommandDeclarations, ReadRefused, RunPlan};

/// What kind of actor starts a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitiatorKind {
    /// A person, at their own seat.
    Person,
    /// An AI seat.
    Ai,
    /// A bot or machine without a person at the keys.
    Bot,
}

/// The first step (1-based position and word) a non-person may not start, or `None`.
pub(crate) fn first_refused_step<D: CommandDeclarations>(
    plan: &RunPlan,
    declarations: &D,
    initiator: InitiatorKind,
) -> Option<(u32, CommandWord)> {
    if initiator == InitiatorKind::Person {
        return None;
    }
    plan.steps().iter().enumerate().find_map(|(at, step)| {
        let declaration = declarations.declaration(&step.module, &step.word)?;
        let barred =
            declaration.human_only || (initiator == InitiatorKind::Ai && declaration.ai_forbidden);
        barred.then(|| (u32::try_from(at + 1).unwrap_or(u32::MAX), step.word.clone()))
    })
}

/// Checks that `initiator` may start `plan`: an AI seat or a bot is refused as a whole when any call step names a `human_only` word
/// (the first step of the photo-session flow is one); an AI seat is also refused for an `ai_forbidden` word. A word the module does
/// not declare is not judged here (the runner refuses it as `word-undeclared`).
///
/// # Errors
/// [`ReadRefused::InitiatorRefused`] naming the first step that bars the initiator.
pub fn check_initiator<D: CommandDeclarations>(
    plan: &RunPlan,
    declarations: &D,
    initiator: InitiatorKind,
) -> Result<(), ReadRefused> {
    match first_refused_step(plan, declarations, initiator) {
        Some((position, word)) => Err(ReadRefused::InitiatorRefused { position, word }),
        None => Ok(()),
    }
}
