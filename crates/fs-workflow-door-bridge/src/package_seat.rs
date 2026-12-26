//! Pattern: Adapter – the door's verified call as the [`Seat`] of the install push: exactly the package host's seat, nothing else.

use fs_core_contract::Acting;
use fs_core_contract::names::ParticipantName;
use fs_core_door_client::Verified;
use fs_workflow_programs::{Origin, Provenance};
use fs_workflow_programs_handler::Seat;

/// The seat the install push accepts. The name is data of the host (the seat record that the profile `seat.packages` names), never a
/// constant and never read from a message. A person, an AI actor, a run of a person and any other module's seat are refused: the
/// call must carry the seat's own name in the stamp the door made, acting as a machine, or as a RUN whose parent is a job of the
/// package host (an install a person or an AI started, so the origin stays visible in the record).
#[derive(Clone, Debug)]
pub struct PackageHostSeat {
    seat: ParticipantName,
}

impl PackageHostSeat {
    /// The seat of the package host, as the seat record names it.
    #[must_use]
    pub const fn named(seat: ParticipantName) -> Self {
        Self { seat }
    }
}

impl Seat<Verified> for PackageHostSeat {
    fn is_package_host(&self, call: &Verified) -> bool {
        let stamp = call.stamp();
        let machine = matches!(stamp.acting(), Acting::Machine | Acting::Run);
        machine && stamp.seat() == Some(&self.seat) && call.write().is_ok()
    }

    fn provenance(&self, call: &Verified) -> Provenance {
        let origin = match call.origin_acting() {
            Acting::Person => Origin::Person,
            Acting::Ai => Origin::Ai,
            Acting::Machine => Origin::Machine,
            Acting::Run => Origin::Run,
            _ => Origin::Unknown,
        };
        Provenance {
            origin,
            seat: call.origin_seat().map(ToString::to_string),
            principal: call.principal().to_string(),
        }
    }
}
