//! Pattern: Adapter – the door's socket as the caller half of an act: the stamp of the person's own connection to the workflow host.

use fs_core_connector::Signed;
use fs_core_contract::ConnectionId;
use fs_core_contract::names::HostName;
use fs_core_door_client::Ask;
use fs_workflow_act_client::ActStamps;

use crate::StampDoor;

/// The stamps of an act, asked of the door for the connection the caller just opened to the workflow host. The door measures who asks
/// (it never reads a person from the ask), so the stamp names the caller the door sees; this adapter only says WHICH host it is for.
pub struct SeatStamps<D> {
    door: D,
    host: HostName,
}

impl<D> SeatStamps<D> {
    /// Stamps for connections to `host`, made by `door`.
    #[must_use]
    pub const fn new(door: D, host: HostName) -> Self {
        Self { door, host }
    }
}

impl<D: StampDoor> ActStamps for SeatStamps<D> {
    fn for_act(&self, connection: &[u8; 16]) -> Option<Signed> {
        self.door.run_stamp(&Ask {
            audience: self.host.clone(),
            connection: ConnectionId::from_bytes(*connection),
            delegated: None,
            run: None,
        })
    }
}
