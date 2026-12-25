//! Pattern: Value Object (parse, don't validate) – the one reference form a `with` value may be: `${ .input.<field> }`, the WHOLE value.
//!
//! No expression language: the reference names a field of the run's subject and nothing else (no path, no index, no operator, no text
//! around it). Anything else that holds `${` is refused by the reader, never guessed.

use std::fmt;

/// The longest field name (a floor, not a profile value: a name this long is no word of any flow).
pub const FIELD_NAME_MAX: usize = 64;

/// Pattern: Value Object – the name of one field of the subject: a lower-case word of letters, digits, `-` and `_`, starting with a letter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldName(String);

impl FieldName {
    /// The name `text`, or `None` when it is not one (empty, too long, a dot, an upper-case letter, a space ...).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut chars = text.chars();
        let first_ok = chars.next().is_some_and(|c| c.is_ascii_lowercase());
        let rest_ok =
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        (first_ok && rest_ok && text.len() <= FIELD_NAME_MAX).then(|| Self(text.to_owned()))
    }

    /// The name as it stands in the subject.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Pattern: Value Object – `${ .input.<field> }` read once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputRef(FieldName);

impl InputRef {
    /// The reference when `text` IS one, whole: optional spaces inside the braces, nothing outside them.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let inner = text.strip_prefix("${")?.strip_suffix('}')?.trim();
        let field = inner.strip_prefix(".input.")?;
        FieldName::parse(field).map(Self)
    }

    /// The field it names.
    #[must_use]
    pub fn field(&self) -> &FieldName {
        &self.0
    }
}

impl fmt::Display for InputRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "${{ .input.{} }}", self.0.as_str())
    }
}

/// The field name that is reserved for the decision of a step: a target cannot report it and a `set` cannot write it.
pub const RESERVED_ANSWER: &str = "answer";
