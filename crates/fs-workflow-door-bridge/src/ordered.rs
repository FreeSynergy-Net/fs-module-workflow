//! Pattern: Adapter – the principal of a verified call as the origin of a run.

use fs_core_door_client::Verified;
use fs_core_value::Reference;
use fs_workflow_runner::Origin;

/// A verified call seen as the order of a run: its principal is who ordered it.
#[derive(Clone, Copy, Debug)]
pub struct Ordered<'a>(pub &'a Verified);

impl Origin for Ordered<'_> {
    fn principal(&self) -> Reference {
        self.0.principal().clone()
    }
}
