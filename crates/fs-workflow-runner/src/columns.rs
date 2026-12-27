//! Pattern: Adapter – the one place where the text of the `literal` and `ref` columns of an `argument` row becomes a typed source.
//!
//! The text of `ref` is read by `ContextRef::parse` (the canonical spelling only: `.subject`, `.input.<name>`,
//! `.step.<step>.<field>`); nothing here has a second spelling, a default or an expression. A row names exactly one of the two columns.

use fs_core_value::{ContextRef, Reference, ValueProblem};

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

/// Why the `seat` column of a step is not a seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatRefused {
    /// The text is not a reference.
    NotAReference(ValueProblem),
    /// The text is a reference but not in its canonical spelling (it would not compare byte-equal with the caller of a stamp).
    NotCanonical,
}

/// The seat a step declares, from the canonical text of its reference: the text must read as a [`Reference`] and write back
/// byte-equal, because the host compares the declared seat with the caller of the stamp byte for byte. Whether the seat is a MACHINE
/// seat is not decided here (the door's seat records say it; until that port exists a caller refuses every seat it cannot classify).
///
/// # Errors
/// [`SeatRefused`] when the text is not a reference or not canonical.
pub fn seat_from_column(text: &str) -> Result<Reference, SeatRefused> {
    let seat = Reference::parse(text).map_err(SeatRefused::NotAReference)?;
    if seat.canonical() == text {
        Ok(seat)
    } else {
        Err(SeatRefused::NotCanonical)
    }
}
