//! Pattern: Value Object – the call of a step as the source writes it (`build-ai:0.0.18@fs`), split once.

use fs_core_value::ValueProblem;

/// The longest part of a call, in bytes.
pub const CALL_PART_MAX: usize = 128;

/// Pattern: Value Object – `<function>:<version>@<namespace>`. Kept as written, split once at the edge. It becomes a
/// `CommandKey` only when the catalog has such a command; until then the call is shown as it is (reason `no-command-yet`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CallRef {
    function: String,
    version: String,
    namespace: String,
}

impl CallRef {
    /// Reads `function:version@namespace`.
    ///
    /// # Errors
    /// `Empty` (nothing, or a missing part), `TooLong` (a part over [`CALL_PART_MAX`]), `Character` (no `:` or `@` in the right
    /// place, a space or a control character).
    pub fn parse(text: &str) -> Result<Self, ValueProblem> {
        if text.is_empty() {
            return Err(ValueProblem::Empty);
        }
        let (head, namespace) = text.rsplit_once('@').ok_or(ValueProblem::Character)?;
        let (function, version) = head.rsplit_once(':').ok_or(ValueProblem::Character)?;
        for part in [function, version, namespace] {
            if part.is_empty() {
                return Err(ValueProblem::Empty);
            }
            if part.len() > CALL_PART_MAX {
                return Err(ValueProblem::TooLong);
            }
            if part
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || matches!(c, ':' | '@'))
            {
                return Err(ValueProblem::Character);
            }
        }
        Ok(Self {
            function: function.to_owned(),
            version: version.to_owned(),
            namespace: namespace.to_owned(),
        })
    }

    /// The function (`build-ai`).
    #[must_use]
    pub fn function(&self) -> &str {
        &self.function
    }

    /// The version as written (`0.0.18`).
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The namespace (`fs`).
    #[must_use]
    pub fn namespace(&self) -> &str {
        &self.namespace
    }
}

impl std::fmt::Display for CallRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}@{}", self.function, self.version, self.namespace)
    }
}
