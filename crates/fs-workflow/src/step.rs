//! Pattern: Value Object (the step as DATA to show; a Command template by shape only, later) – one step of a workflow.
//!
//! Name: `fs_actor_kinds::Step` already exists (a state step of an actor kind); this one is `fs_workflow::Step` and is never
//! re-exported beside it.

use crate::{
    ActorType, CallRef, Foreign, GateName, Shown, StepActor, StepId, StepKindWord, TaskKind,
};
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::MultilineText;

/// Pattern: Value Object – a step as the read slice shows it: the fields of the kind `steps`. Every part of the source that has
/// no field here stays in `foreign`. A step with an unknown task key has no `kind_word` and all of its source in `foreign`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Step {
    id: StepId,
    position: u32,
    /// The task key of the source (`call`, `do` ...); `None` when the source's word is not a known one.
    pub kind_word: Option<StepKindWord>,
    /// Who does the step.
    pub actor: Option<StepActor>,
    /// The AS2 type of that actor.
    pub actor_type: Option<ActorType>,
    /// Whether the step is objective (a machine can check it) or subjective (a person or an AI judges it).
    pub task_kind: Option<TaskKind>,
    /// The gate the step stands behind.
    pub gate: Option<GateName>,
    /// The permit profile of the bot seat that runs it.
    pub bot_seat: Option<ProfileRef>,
    /// What the step is for.
    pub summary: Option<Shown<MultilineText>>,
    /// The call, when the source has one that reads as `function:version@namespace`.
    pub call: Option<CallRef>,
    /// Parts of the source without a field here (raw expression parts, a call that does not read, unknown keys).
    pub foreign: Vec<Foreign>,
}

impl Step {
    /// A step with only its id; the position is set by the workflow that takes it.
    #[must_use]
    pub fn new(id: StepId) -> Self {
        Self {
            id,
            position: 0,
            kind_word: None,
            actor: None,
            actor_type: None,
            task_kind: None,
            gate: None,
            bot_seat: None,
            summary: None,
            call: None,
            foreign: Vec::new(),
        }
    }

    /// The id.
    #[must_use]
    pub fn id(&self) -> &StepId {
        &self.id
    }

    /// The place in its workflow, counted from 0 (set by [`Workflow::add_step`](crate::Workflow::add_step)).
    #[must_use]
    pub fn position(&self) -> u32 {
        self.position
    }

    pub(crate) fn placed(mut self, position: u32) -> Self {
        self.position = position;
        self
    }
}
