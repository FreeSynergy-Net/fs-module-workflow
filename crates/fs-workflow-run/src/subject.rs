//! Pattern: Value Object – the typed subject of a run: the record it is about and the fields it brings, never raw strings that a step must interpret.
//!
//! A data workflow (`object.create.direct` …) is written once for every kind; WHAT it acts on comes from the run, not from the
//! file: the `call` step gets the subject merged into its arguments (a step's own `with` wins on the same field). Expressions stay
//! refused; the subject is data the caller of the run hands in, and the door still judges every command it ends in.

use fs_kernel_interfaces::module::{Refusal, Value, kinds};

/// The argument name of the record a command is about: the identity every kind brings (the base kind `Object`).
pub const RECORD_FIELD: &str = "id";

/// Pattern: Value Object – a reference to one record, checked once at the edge (parse, don't validate).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordRef(String);

impl RecordRef {
    /// The reference `text`.
    ///
    /// # Errors
    /// `bad-arguments`: empty, or longer than a line a record id has any use for, or with a control character or a space.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    pub fn parse(text: &str) -> Result<Self, Refusal> {
        let good = !text.is_empty()
            && text.len() <= 256
            && text.chars().all(|c| !c.is_control() && !c.is_whitespace());
        if good {
            Ok(Self(text.to_owned()))
        } else {
            Err(Refusal::saying(
                &kinds::BAD_ARGUMENTS,
                "a record reference is one short word without spaces",
            ))
        }
    }

    /// The reference as text (for the wire edge).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Pattern: Value Object – what a run is about: an optional record and the fields it carries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Subject {
    record: Option<RecordRef>,
    fields: Vec<Value>,
}

impl Subject {
    /// A run about nothing in particular (the default).
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// A run about the record `record`.
    #[must_use]
    pub fn of(record: RecordRef) -> Self {
        Self {
            record: Some(record),
            fields: Vec::new(),
        }
    }

    /// With the field `path` = `text`.
    #[must_use]
    pub fn with_field(mut self, path: &str, text: &str) -> Self {
        self.fields.push(Value::new(path, text));
        self
    }

    /// The text of the field `path` the subject carries (the last one, when it carries it twice).
    #[must_use]
    pub fn field_text(&self, path: &str) -> Option<&str> {
        self.fields
            .iter()
            .rev()
            .find(|v| v.path == path)
            .map(|v| v.text.as_str())
    }

    /// The record, if the run is about one.
    #[must_use]
    pub fn record(&self) -> Option<&RecordRef> {
        self.record.as_ref()
    }

    /// The arguments of a step: the subject first (record, then fields), then the step's own `with`; on the same field the
    /// step's own value wins.
    #[must_use]
    pub fn merged_with(&self, own: &[Value]) -> Vec<Value> {
        let mut all: Vec<Value> = self
            .record
            .iter()
            .map(|record| Value::new(RECORD_FIELD, record.as_str()))
            .chain(self.fields.iter().cloned())
            .filter(|from_subject| own.iter().all(|mine| mine.path != from_subject.path))
            .collect();
        all.extend(own.iter().cloned());
        all
    }
}
