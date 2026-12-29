//! Pattern: Adapter – a verified call seen as the order of a run.

use fs_core_contract::Acting;
use fs_core_door_client::Verified;
use fs_core_value::Reference;
use fs_workflow_runner::{InitiatorKind, Origin};

/// A verified call as the origin of a run: its principal is who ordered it, and the run's door ask can only be made from it
/// (`RunOf::new(run, verified.parent())`: the host never holds the raw stamp itself).
#[derive(Clone, Copy, Debug)]
pub struct Ordered<'a>(pub &'a Verified);

impl Origin for Ordered<'_> {
    fn principal(&self) -> Reference {
        self.0.principal().clone()
    }

    /// An AI (its own stamp or its origin) is `Ai`, only a person acting as themselves is `Person`, everything else (a machine, a run) is
    /// `Bot`: the door's stamp decides, nothing else. A DELEGATED person stamp (one that acts for another person) is `Bot` too: a `human_only` word
    /// needs the person themselves, and the door does not yet say that a delegation covers a word (card). A sub-run started by a person's run is therefore `Bot` TODAY (the run is the actor): a `human_only` word
    /// inside a sub-run is refused. That is the fail-closed choice until the root initiator is carried (card in CHECKLIST.md).
    fn kind(&self) -> InitiatorKind {
        if self.0.stamp().acting() == Acting::Ai || self.0.origin_acting() == Acting::Ai {
            InitiatorKind::Ai
        } else if self.0.stamp().acting() == Acting::Person && self.0.stamp().delegated().is_none()
        {
            InitiatorKind::Person
        } else {
            InitiatorKind::Bot
        }
    }
}
