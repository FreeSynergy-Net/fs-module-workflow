//! The run link the door made.
//!
//! Pattern: Value object – what the door granted: the permit that applies and how deep in runs it sits.

use crate::Permit;

/// A started run: the permit that applies (never wider than the request or the starter's) and the depth (1 = first run).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunLink {
    permit: Permit,
    depth: u32,
}

impl RunLink {
    /// A link of `permit` at `depth`.
    #[must_use]
    pub fn new(permit: Permit, depth: u32) -> Self {
        Self { permit, depth }
    }

    /// What the run may do.
    #[must_use]
    pub fn permit(&self) -> &Permit {
        &self.permit
    }

    /// How deep the run sits (1 = started by a person).
    #[must_use]
    pub fn depth(&self) -> u32 {
        self.depth
    }
}
