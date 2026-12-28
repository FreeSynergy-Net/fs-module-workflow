//! Pattern: Value Object - why a flow file is refused (a stable code and a sentence that names the place), the bounds, the profile.

use std::fmt;

/// Why a flow file is refused.
#[derive(Debug, PartialEq, Eq)]
pub struct FlowProblem {
    code: &'static str,
    text: String,
}

impl FlowProblem {
    pub(crate) fn new(code: &'static str, text: impl Into<String>) -> Self {
        Self {
            code,
            text: text.into(),
        }
    }

    /// The stable code of the refusal (`short-not-toml`, `short-unknown-key`, `short-file-too-large`, ...).
    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.code
    }
}

impl fmt::Display for FlowProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for FlowProblem {}

/// The profile of a flow file (the words of `[workflow] profile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// A shipped workflow file: no actor, no gate.
    Data,
    /// A flow of the pipes: it may describe actor and gate.
    Process,
}

impl Profile {
    /// The word of the file.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Data => "data",
            Self::Process => "process",
        }
    }
}

/// The bounds of a read, checked before the text is parsed. The shipped values are code floors; a caller may only tighten them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes of the file.
    pub file_bytes: usize,
    /// The most `[[step]]` tables.
    pub steps: usize,
}

impl Limits {
    /// The code floors: 1 MiB and 512 steps.
    pub const FLOOR: Self = Self {
        file_bytes: 1024 * 1024,
        steps: 512,
    };

    /// The tighter of `self` and the floor, per bound (a caller can never raise a bound).
    #[must_use]
    pub fn tightened(self) -> Self {
        Self {
            file_bytes: self.file_bytes.min(Self::FLOOR.file_bytes),
            steps: self.steps.min(Self::FLOOR.steps),
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::FLOOR
    }
}
