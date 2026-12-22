//! Pattern: Value Object under the Layer Supertype `CheckedName` – why a part is kept as Foreign; the reasons are DATA.

use crate::words::lower_words;
use fs_kernel_types::{CheckedName, TypeProblem};

/// The shipped reasons, one per line (`data/foreign-reasons.txt`).
const SHIPPED: &str = include_str!("../data/foreign-reasons.txt");

/// The longest reason, in bytes.
pub const FOREIGN_REASON_MAX: usize = 64;

/// Pattern: Value Object – the reason a part has no object (`comment`, `expression`, `off-spec`, `not-in-model`,
/// `no-command-yet`): lower-case words joined by `-`. Open on purpose: an importer may say a reason of its own; the shipped
/// set is data, not an enum with branches.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ForeignReason(String);

impl ForeignReason {
    /// The shipped reasons, in file order.
    ///
    /// # Panics
    /// Never for the shipped file (a test reads every line).
    #[must_use]
    pub fn shipped() -> Vec<Self> {
        SHIPPED
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| Self::parse(l).expect("a shipped reason is a valid word"))
            .collect()
    }
}

impl CheckedName for ForeignReason {
    fn parse(text: &str) -> Result<Self, TypeProblem> {
        lower_words(text, FOREIGN_REASON_MAX)?;
        Ok(Self(text.to_owned()))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ForeignReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
