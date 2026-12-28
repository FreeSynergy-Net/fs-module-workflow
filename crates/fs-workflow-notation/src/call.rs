//! The call text of a step: `function:version@namespace`.
//!
//! Pattern: Value Object - the ONE scanner of the call text; the function is a command word and the namespace a module name, so a call
//! can never carry a reference or a free text as its word or module.

use fs_core_format_synonyms::command_word;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};

use crate::error::{Problem, WorkflowError};

/// The longest version text, in bytes.
const VERSION_MAX: usize = 32;

/// The word, the version and the module a step calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallText {
    word: CommandWord,
    version: String,
    module: ModuleName,
}

impl CallText {
    /// Reads `function:version@namespace`.
    ///
    /// # Errors
    /// [`Problem::CallForm`] (no `@` or no `:` in the right place), [`Problem::CallWord`], [`Problem::CallVersion`],
    /// [`Problem::CallModule`].
    pub fn parse(text: &str) -> Result<Self, WorkflowError> {
        let form = || WorkflowError::at(Problem::CallForm, "call");
        let (head, namespace) = text.rsplit_once('@').ok_or_else(form)?;
        let (function, version) = head.rsplit_once(':').ok_or_else(form)?;
        // A standard's name (`createItem`, any case) is the canonical word; any other function must be a command word as written.
        let word =
            command_word(function).ok_or_else(|| WorkflowError::at(Problem::CallWord, "call"))?;
        let module = ModuleName::parse(namespace)
            .map_err(|_| WorkflowError::at(Problem::CallModule, "call"))?;
        if version.is_empty()
            || version.len() > VERSION_MAX
            || version
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || matches!(c, ':' | '@'))
        {
            return Err(WorkflowError::at(Problem::CallVersion, "call"));
        }
        Ok(Self {
            word,
            version: version.to_owned(),
            module,
        })
    }

    /// The command word.
    #[must_use]
    pub const fn word(&self) -> &CommandWord {
        &self.word
    }

    /// The version as written (`1`, `0.0.18`).
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The module.
    #[must_use]
    pub const fn module(&self) -> &ModuleName {
        &self.module
    }
}
