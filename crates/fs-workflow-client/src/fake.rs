//! A door that answers like the real one, for tests.
//!
//! Pattern: Fake (Test Double) of the port; the rows of [`crate::kit`] hold it to the contract.

use std::collections::HashMap;

use fs_kernel_types::CommandWord;

use crate::{HandleBook, Permit, Refused, RunLink, RunStarter, Seat, StartRequest, WorkflowName};

/// The name of a profile (a named value set the door resolves; what a workflow object lists in its metadata).
pub type ProfileName = CommandWord;

/// The starter's own permit for a first run and how deep runs may go.
pub struct FakeDoor {
    starter: Permit,
    depth_limit: u32,
    book: HandleBook,
    default_profile: Permit,
    profiles: HashMap<ProfileName, Permit>,
    workflows: HashMap<WorkflowName, ProfileName>,
}

impl FakeDoor {
    /// A door that grants a person's first run `starter`, and allows `depth_limit` levels of runs.
    #[must_use]
    pub fn new(starter: Permit, depth_limit: u32) -> Self {
        Self {
            starter,
            depth_limit,
            book: HandleBook::new(),
            default_profile: Permit::new([], 0),
            profiles: HashMap::new(),
            workflows: HashMap::new(),
        }
    }

    /// The shipped default profile: what a workflow that names no profile asks for.
    #[must_use]
    pub fn with_default(mut self, permit: Permit) -> Self {
        self.default_profile = permit;
        self
    }

    /// A profile of the door's store.
    #[must_use]
    pub fn with_profile(mut self, name: ProfileName, permit: Permit) -> Self {
        self.profiles.insert(name, permit);
        self
    }

    /// The workflow object names this profile in its metadata (an unknown name is refused when the workflow starts).
    #[must_use]
    pub fn with_workflow(mut self, workflow: WorkflowName, profile: ProfileName) -> Self {
        self.workflows.insert(workflow, profile);
        self
    }

    /// What the workflow asks for: its named profile, else the default; an unknown profile name refuses.
    fn asked(&self, request: &StartRequest) -> Result<&Permit, Refused> {
        match self.workflows.get(request.workflow()) {
            None => Ok(&self.default_profile),
            Some(name) => self
                .profiles
                .get(name)
                .ok_or(Refused::Forbidden("unknown-profile")),
        }
    }
}

impl FakeDoor {
    /// Whether this door's own book knows the handle (never what the caller says about it).
    pub(crate) fn knows(&self, handle: &crate::RunHandle) -> bool {
        self.book.lookup(handle).is_some()
    }

    /// What the door would grant, without making a run.
    fn grant(&self, by: &Seat, request: &StartRequest) -> Result<(Permit, u32), Refused> {
        let asked = self.asked(request)?;
        let (permit, depth) = match by {
            Seat::Person => (self.starter.meet(asked), 1),
            Seat::InRun(handle) => {
                // what the run has is what the DOOR's book says, never what the caller says
                let Some((parent, depth)) = self.book.lookup(handle) else {
                    return Err(Refused::Forbidden("unknown-run"));
                };
                if !parent.lists(&Permit::start_command()) {
                    return Err(Refused::Forbidden("run-start-not-listed"));
                }
                (parent.meet(asked), depth + 1)
            }
            _ => return Err(Refused::Forbidden("no-profile")),
        };
        if depth > self.depth_limit {
            return Err(Refused::TooDeep);
        }
        Ok((permit, depth))
    }
}

impl RunStarter for FakeDoor {
    fn start(&self, by: &Seat, request: &StartRequest) -> Result<RunLink, Refused> {
        let (permit, depth) = self.grant(by, request)?;
        Ok(self.book.issue(permit, depth))
    }

    fn may_start(&self, by: &Seat, request: &StartRequest) -> Result<(), Refused> {
        self.grant(by, request).map(|_| ())
    }
}
