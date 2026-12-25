//! Pattern: Value Object – a flow file as the short form reads it (the plan and the header facts beside it) and who reads it.

use fs_workflow_run::{Plan, ShippedVersion};

/// Where a flow file comes from: the reader accepts the binding key `for` (it names a PROGRAM) only from the package host's install of
/// the package that ships the file. Any other reading (a person's own import, a plain folder read, a tool) refuses a file that writes
/// `for`, so a file can never claim a program outside the install.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The package host's install of the package that ships the file.
    PackageHost,
    /// Every other reading.
    Other,
}

/// A flow file as read: the plan the runner runs and the header facts of the file that are not part of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    /// The plan.
    pub plan: Plan,
    /// The version the file says (`[workflow] version`), when it says one.
    pub version: Option<ShippedVersion>,
}

impl Flow {
    /// A flow of `plan` with no header facts.
    #[must_use]
    pub fn of(plan: Plan) -> Self {
        Self {
            plan,
            version: None,
        }
    }
}
