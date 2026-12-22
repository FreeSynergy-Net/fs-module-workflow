//! Pattern: Value Object under the Layer Supertype `CheckedName` – the name of a gate a step stands behind.

use crate::words::lower_words;
use fs_kernel_types::{CheckedName, TypeProblem};

/// The longest name of a gate, in bytes.
pub const GATE_NAME_MAX: usize = 64;

/// Pattern: Value Object – the name of a gate (`none`, `human`, `opus-yes`): lower-case words joined by `-`. Which gates exist and
/// what they ask is data of the run slice (the `ConditionSpec` comes with the edit slice); here only the name is kept and shown.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GateName(String);

impl CheckedName for GateName {
    fn parse(text: &str) -> Result<Self, TypeProblem> {
        lower_words(text, GATE_NAME_MAX)?;
        Ok(Self(text.to_owned()))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for GateName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
