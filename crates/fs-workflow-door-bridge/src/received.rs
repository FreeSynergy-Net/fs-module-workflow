//! Pattern: Decorator over the door client's checker – the verified call AND the signed stamp it was verified from.
//!
//! A run asks the door for its own stamp with the stamp of the call it starts from (the parent). The connector's serve loop hands a
//! handler only the checked `Verified`, so this checker keeps the `Signed` beside it, in one value the handler gets.

use fs_core_connector::{Checker, ConnectionFacts, Signed};
use fs_core_door_client::{DoorClient, Reason, Verified};
use fs_core_value::Reference;
use fs_workflow_runner::Origin;

/// A verified call and the signed stamp it came with.
#[derive(Clone, Debug)]
pub struct Received {
    verified: Verified,
    parent: Signed,
}

impl Received {
    /// What the door client checked.
    #[must_use]
    pub const fn verified(&self) -> &Verified {
        &self.verified
    }

    /// The stamp as it came: what a run asks the door to take its principal from.
    #[must_use]
    pub const fn parent(&self) -> &Signed {
        &self.parent
    }
}

impl Origin for Received {
    fn principal(&self) -> Reference {
        self.verified.principal().clone()
    }
}

/// The door client as a checker that keeps the stamp.
pub struct KeepStamp<'a>(pub &'a DoorClient);

impl Checker for KeepStamp<'_> {
    type Verified = Received;
    type Reason = Reason;

    fn check(&self, facts: &ConnectionFacts, signed: Option<&Signed>) -> Result<Received, Reason> {
        let verified = self.0.check(facts, signed)?;
        // `check` passed, so a stamp was there.
        let parent = signed.cloned().ok_or(Reason::Missing)?;
        Ok(Received { verified, parent })
    }
}
