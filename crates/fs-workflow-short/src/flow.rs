//! Pattern: Value Object – a flow file as the short form reads it (the plan and the header facts beside it) and who reads it.

use fs_kernel_interfaces::module::ProgramName;
use fs_kernel_types::CheckedName as _;
use fs_workflow_run::{Plan, ShippedVersion};

use std::fmt;

/// Where a flow file comes from: the binding key `for` names a PROGRAM, so it is accepted only on the package host's install of the
/// package that ships the file, and only when it names one of THAT package's own programs (the host hands the list in from the
/// checked package, never from a file; a package with no program accepts no `for`). Any other reading (a person's own import, a
/// plain folder read, a tool) refuses a file that writes `for`, so a file never claims a program, and a package never claims another
/// package's program. A file without `for` reads under every origin and binds no program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin<'a> {
    /// The package host's install of the package that ships the file; the programs are the installing package's own.
    PackageHost(&'a [ProgramName]),
    /// Every other reading.
    Other,
}

/// Why a `for` is refused (the typed reason; the reader that reports it names the file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramRefusal {
    /// `for` read outside the package host's install.
    OutsideInstall,
    /// `for` names a program that is not one of the installing package's own (a package with no program owns none).
    NotTheInstallingPackages {
        /// The program the file names.
        named: String,
    },
    /// `for` is written but holds no text.
    NoText,
}

impl fmt::Display for ProgramRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutsideInstall => f.write_str(
                "`for` names a program and is read only on the package host's install of the package that ships the file",
            ),
            Self::NotTheInstallingPackages { named } => write!(
                f,
                "`for` names the program `{named}`, which is not a program of the installing package: a package binds only its own programs"
            ),
            Self::NoText => f.write_str("`for` holds no text"),
        }
    }
}

impl Origin<'_> {
    /// Whether a file read from here may bind `named` with `for`.
    ///
    /// # Errors
    /// [`ProgramRefusal`]: outside the install, or a program the installing package does not own.
    pub fn may_bind(self, named: &str) -> Result<(), ProgramRefusal> {
        match self {
            Self::Other => Err(ProgramRefusal::OutsideInstall),
            Self::PackageHost(own) if own.iter().any(|program| program.as_str() == named) => Ok(()),
            Self::PackageHost(_) => Err(ProgramRefusal::NotTheInstallingPackages {
                named: named.to_owned(),
            }),
        }
    }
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

/// Why a flow file is refused (the sentence names the place).
#[derive(Debug, PartialEq, Eq)]
pub struct FlowProblem {
    text: String,
    refusal: Option<ProgramRefusal>,
}

impl FlowProblem {
    /// The refusal of a file for its `for` (the sentence and the typed reason).
    pub(crate) fn for_program(refusal: ProgramRefusal) -> Self {
        Self {
            text: format!("[workflow]: {refusal}"),
            refusal: Some(refusal),
        }
    }

    /// The typed reason when the file was refused for its `for`.
    #[must_use]
    pub fn program_refusal(&self) -> Option<&ProgramRefusal> {
        self.refusal.as_ref()
    }
}

impl fmt::Display for FlowProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for FlowProblem {}

pub(crate) fn problem(text: impl Into<String>) -> FlowProblem {
    FlowProblem {
        text: text.into(),
        refusal: None,
    }
}
