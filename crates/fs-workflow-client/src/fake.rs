//! A door that answers like the real one, for tests.
//!
//! Pattern: Fake (Test Double) of the port; the rows of [`crate::kit`] hold it to the contract.

use crate::{Command, Permit, Refused, RunLink, RunStarter, Seat, StartRequest};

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
        match by {
            Seat::Person => Ok(RunLink::new(self.starter.meet(request.asked()), 1)),
            Seat::InRun(own) => {
                if !own.lists(&Command::start()) {
                    return Err(Refused::Forbidden("run-start-not-listed"));
                }
                // a child is limited by its parent's permit AND the starter's, and by the depth
                let permit = own.meet(request.asked());
                Ok(RunLink::new(permit, 2))
            }
            Seat::Ai | Seat::Bot | Seat::Module => Err(Refused::Forbidden("no-profile")),
        }
        .and_then(|link| {
            if link.depth() > self.depth_limit {
                Err(Refused::TooDeep)
            } else {
                Ok(link)
            }
        })
    }
}
