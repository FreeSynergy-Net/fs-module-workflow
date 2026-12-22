//! A door that answers like the real one, for tests.
//!
//! Pattern: Fake (Test Double) of the port; the rows of [`crate::kit`] hold it to the contract.

use crate::{HandleBook, Permit, Refused, RunLink, RunStarter, Seat, StartRequest};

/// The starter's own permit for a first run and how deep runs may go.
pub struct FakeDoor {
    starter: Permit,
    depth_limit: u32,
    book: HandleBook,
}

impl FakeDoor {
    /// A door that grants a person's first run `starter`, and allows `depth_limit` levels of runs.
    #[must_use]
    pub fn new(starter: Permit, depth_limit: u32) -> Self {
        Self {
            starter,
            depth_limit,
            book: HandleBook::new(),
        }
    }
}

impl RunStarter for FakeDoor {
    fn start(&self, by: &Seat, request: &StartRequest) -> Result<RunLink, Refused> {
        let (permit, depth) = match by {
            Seat::Person => (self.starter.meet(request.asked()), 1),
            Seat::InRun(handle) => {
                // what the run has is what the DOOR's book says, never what the caller says
                let Some((parent, depth)) = self.book.lookup(handle) else {
                    return Err(Refused::Forbidden("unknown-run"));
                };
                if !parent.lists(&Permit::start_command()) {
                    return Err(Refused::Forbidden("run-start-not-listed"));
                }
                (parent.meet(request.asked()), depth + 1)
            }
            _ => return Err(Refused::Forbidden("no-profile")),
        };
        if depth > self.depth_limit {
            return Err(Refused::TooDeep);
        }
        Ok(self.book.issue(permit, depth))
    }
}
