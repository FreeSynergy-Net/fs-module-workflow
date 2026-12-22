//! A door that answers like the real one, for tests.
//!
//! Pattern: Fake (Test Double) of the port; the rows of [`crate::kit`] hold it to the contract.

use crate::{Permit, Refused, RunLink, RunStarter, Seat, StartRequest};

/// The starter's own permit for a first run and how deep runs may go.
pub struct FakeDoor {
    starter: Permit,
    depth_limit: u32,
}

impl FakeDoor {
    /// A door that grants a person's first run `starter`, and allows `depth_limit` levels of runs.
    #[must_use]
    pub fn new(starter: Permit, depth_limit: u32) -> Self {
        Self {
            starter,
            depth_limit,
        }
    }
}

impl RunStarter for FakeDoor {
    fn start(&self, by: &Seat, request: &StartRequest) -> Result<RunLink, Refused> {
        let link = match by {
            Seat::Person => RunLink::new(self.starter.meet(request.asked()), 1),
            Seat::InRun(parent) => {
                if !parent.permit().lists(&Permit::start_command()) {
                    return Err(Refused::Forbidden("run-start-not-listed"));
                }
                // a child is limited by the permit of the run above AND the request, and sits one deeper
                RunLink::new(parent.permit().meet(request.asked()), parent.depth() + 1)
            }
            _ => return Err(Refused::Forbidden("no-profile")),
        };
        if link.depth() > self.depth_limit {
            return Err(Refused::TooDeep);
        }
        Ok(link)
    }
}
