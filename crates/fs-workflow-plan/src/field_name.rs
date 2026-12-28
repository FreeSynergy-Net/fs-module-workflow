//! Pattern: Value Object (parse, don't validate) – the name of one typed field a step reports or a `set` keeps.

/// The longest field name, in bytes.
pub const FIELD_NAME_MAX: usize = 64;

/// A field name: a lower-case letter first, then lower-case letters, digits, `-` or `_`, at most [`FIELD_NAME_MAX`] bytes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FieldName(String);

impl FieldName {
    /// The name `text`, or `None` when it has another form.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut chars = text.chars();
        let first_ok = chars.next().is_some_and(|c| c.is_ascii_lowercase());
        let rest_ok =
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        (first_ok && rest_ok && text.len() <= FIELD_NAME_MAX).then(|| Self(text.to_owned()))
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
