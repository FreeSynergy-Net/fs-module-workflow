//! The run link the door made.
//!
//! Pattern: Value object – what the door granted: the permit that applies, how deep in runs it sits, and the opaque handle of the run.
//! It cannot be built by a caller: only [`crate::HandleBook::issue`] makes one.

use crate::{Permit, RunHandle};

/// A started run: the permit that applies (never wider than the request or the starter's) and the depth (1 = first run).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunLink {
    handle: RunHandle,
    permit: Permit,
    depth: u32,
}

impl RunLink {
    pub(crate) fn minted(handle: RunHandle, permit: Permit, depth: u32) -> Self {
        Self {
            handle,
            permit,
            depth,
        }
    }

    /// The handle a child run is asked with (the seat inside this run).
    #[must_use]
    pub fn handle(&self) -> &RunHandle {
        &self.handle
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
