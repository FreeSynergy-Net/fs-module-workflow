//! Pattern: Value Object (closed set of three) – one typed literal of a plan: a text, a whole number or a flag.

/// A typed literal. A new kind must be written in `canonical.rs` before it compiles.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TypedValue {
    /// A text.
    Text(String),
    /// A whole number.
    Whole(i64),
    /// A flag.
    Flag(bool),
}
