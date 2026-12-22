//! What a run is told: named typed values and references to objects.
//!
//! Pattern: Value object – the arguments of a run, built once at the edge (a form, a click): a value has its kind, an object is
//! named by its id and never copied (CUT 3d-games section 5a: `piece`, `to` are names of objects, not their content).

use fs_kernel_types::{CommandWord, ObjectId};

/// One typed value.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldValue {
    /// A text a person typed.
    Text(String),
    /// A whole number.
    Whole(i64),
    /// Yes or no.
    Flag(bool),
}

/// The arguments of one run: named values and named references.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunInput {
    fields: Vec<(CommandWord, FieldValue)>,
    refs: Vec<(CommandWord, ObjectId)>,
}

impl RunInput {
    /// No arguments.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// With one more value.
    #[must_use]
    pub fn with_field(mut self, name: CommandWord, value: FieldValue) -> Self {
        self.fields.push((name, value));
        self
    }

    /// With one more reference to an object.
    #[must_use]
    pub fn with_ref(mut self, name: CommandWord, object: ObjectId) -> Self {
        self.refs.push((name, object));
        self
    }

    /// The named values.
    #[must_use]
    pub fn fields(&self) -> &[(CommandWord, FieldValue)] {
        &self.fields
    }

    /// The named references.
    #[must_use]
    pub fn refs(&self) -> &[(CommandWord, ObjectId)] {
        &self.refs
    }
}
