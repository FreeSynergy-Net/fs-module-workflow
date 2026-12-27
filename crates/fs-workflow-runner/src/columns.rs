//! Pattern: Adapter – the one place where the text of the `literal` and `ref` columns of an `argument` row becomes a typed source.
//!
//! The text of `ref` is read by `ContextRef::parse` (the canonical spelling only: `.subject`, `.input.<name>`,
//! `.step.<step>.<field>`); nothing here has a second spelling, a default or an expression. A row names exactly one of the two columns.

use fs_core_value::{ContextRef, ValueProblem};

use crate::rows::SourceRow;

/// Why the columns of an argument row are not a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnRefused {
    /// Both a literal and a reference are set.
    Both,
    /// Neither is set.
    Neither,
    /// The text of the reference is not a reference; the reason is the one the value crate names.
    BadReference(ValueProblem),
}

/// The source an argument row names: its `literal` column or its `ref` column, never both and never none. An empty `ref` text is a
/// refusal, not "unset": a column that is not written is `None`.
///
/// # Errors
/// [`ColumnRefused`] when both or neither is given, or when the reference text is not canonical.
pub fn source_from_columns(
    literal: Option<&str>,
    reference: Option<&str>,
) -> Result<SourceRow, ColumnRefused> {
    match (literal, reference) {
        (Some(_), Some(_)) => Err(ColumnRefused::Both),
        (None, None) => Err(ColumnRefused::Neither),
        (Some(text), None) => Ok(SourceRow::Literal(text.to_owned())),
        (None, Some(text)) => ContextRef::parse(text)
            .map(SourceRow::Context)
            .map_err(ColumnRefused::BadReference),
    }
}
