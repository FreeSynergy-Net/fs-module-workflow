//! What a run is told: named typed values and references to objects.
//!
//! Pattern: Value object – the arguments of a run, built once at the edge (a form, a click): a value has its kind, an object is
//! named by its id and never copied (CUT 3d-games section 5a: `piece`, `to` are names of objects, not their content).

use fs_kernel_interfaces::module::{RecordId, TargetType};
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

/// What an action is about: the type and, when one exists, the record, as the two words every asker and owner of a record share
/// (`TargetType` and `RecordId` of the interface crate; never two bare texts the run must interpret).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunTarget {
    kind: TargetType,
    record: Option<RecordId>,
}

impl RunTarget {
    /// The record `record` of the type `kind`.
    #[must_use]
    pub fn new(kind: TargetType, record: RecordId) -> Self {
        Self {
            kind,
            record: Some(record),
        }
    }

    /// The whole type with no record yet (a generic action that makes a record: `object.create`).
    #[must_use]
    pub fn of_kind(kind: TargetType) -> Self {
        Self { kind, record: None }
    }

    /// The type of the record.
    #[must_use]
    pub fn kind(&self) -> &TargetType {
        &self.kind
    }

    /// The record, when the action is about one (a kind-only target has none).
    #[must_use]
    pub fn record(&self) -> Option<&RecordId> {
        self.record.as_ref()
    }
}

/// The arguments of one run: named values and named references.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunInput {
    fields: Vec<(CommandWord, FieldValue)>,
    refs: Vec<(CommandWord, ObjectId)>,
    target: Option<RunTarget>,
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

    /// With the record the action is about (the target of a button or an MCP call).
    #[must_use]
    pub fn about(mut self, target: RunTarget) -> Self {
        self.target = Some(target);
        self
    }

    /// The record the action is about, when it has one.
    #[must_use]
    pub fn target(&self) -> Option<&RunTarget> {
        self.target.as_ref()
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
