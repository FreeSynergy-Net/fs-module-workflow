//! Pattern: Adapter – the door client's owner rule and write grant as the [`Gate`] of the Act path.

use fs_core_door_client::OwnerRule;
use fs_core_value::Reference;
use fs_workflow_act_handler::Gate;

use crate::Received;

/// Only the owner of the installation, acting as themselves, and only while writes are open.
#[derive(Clone, Debug)]
pub struct OwnerGate(OwnerRule);

impl OwnerGate {
    /// The gate for the owner of this installation (a fact the host is given, never read from a message).
    #[must_use]
    pub const fn of(owner: Reference) -> Self {
        Self(OwnerRule::new(owner))
    }
}

impl Gate<Received> for OwnerGate {
    fn admits(&self, call: &Received) -> Result<(), &'static str> {
        self.0.check(call.verified()).map_err(|_| "not-owner")?;
        call.verified()
            .write()
            .map(|_| ())
            .map_err(|_| "writes-stopped")
    }
}
