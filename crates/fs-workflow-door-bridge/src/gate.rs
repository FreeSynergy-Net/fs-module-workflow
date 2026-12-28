//! Pattern: Adapter – the door client's owner rule and write grant as the [`Gate`] of the Act path.

use fs_core_contract::Acting;
use fs_core_door_client::{OwnerRule, Verified};
use fs_core_value::Reference;
use fs_workflow_act_handler::Gate;

/// The stable code of an AI seat at the start (`workflow.act` is for people until the controllers' fallback exists): it answers the same
/// for a workflow that exists and one that does not, because the gate runs before any plan is read.
pub const AI_SEAT_REFUSED: &str = "ai-seat-refused";

/// Only the owner of the installation, acting as themselves, and only while writes are open. An AI seat is refused FIRST, by the stamp the
/// door verified: its acting kind or its origin is AI (a list that wrongly offers the word to an AI seat changes nothing).
#[derive(Clone, Debug)]
pub struct OwnerGate(OwnerRule);

impl OwnerGate {
    /// The gate for the owner of this installation (a fact the host is given, never read from a message).
    #[must_use]
    pub const fn of(owner: Reference) -> Self {
        Self(OwnerRule::new(owner))
    }
}

impl Gate<Verified> for OwnerGate {
    fn admits(&self, call: &Verified) -> Result<(), &'static str> {
        if call.stamp().acting() == Acting::Ai || call.origin_acting() == Acting::Ai {
            return Err(AI_SEAT_REFUSED);
        }
        self.0.check(call).map_err(|_| "not-owner")?;
        call.write().map(|_| ()).map_err(|_| "writes-stopped")
    }
}
