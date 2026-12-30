//! Pattern: Port (write side of the host's record writes, as the module sees it) – the two kinds of a run as RECORDS: `workflow-runs`
//! (the header) and `run-step` (one record per step phase, its typed result as owned parts). CUT-run-step-kind, rows M1-M3 of pair 1.
//!
//! The port knows no host. It is the shape of the host's unit of work (one all-or-nothing write of `Create` and `PutOwn` operations)
//! plus two reads; the host stamps what the run's native must never supply (`position`, `at`, `initiator`). The real adapter is the
//! host's; [`crate::kit::MemoryRunRecords`] is the fake that judges the same way.

use fs_workflow::MetadataValue;

use crate::{ConsentStart, Stored};

/// The kind of the run header record.
pub const RUN_KIND: &str = "workflow-runs";
/// The kind of one step phase record.
pub const STEP_KIND: &str = "run-step";

/// The name of a stored record, made by the host.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecordName(String);

impl RecordName {
    /// A name from the host's own text.
    #[must_use]
    pub fn of(text: &str) -> Self {
        Self(text.to_owned())
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What the HOST stamps in the same write; the caller never gives these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stamp {
    /// The instant of the write.
    Now,
    /// The initiator of the connection (the door stamp).
    Initiator,
    /// 1 + the highest value this field has among the records of the same kind with the same `within` reference (no gap).
    Sequence {
        /// The reference field that groups the records.
        within: &'static str,
    },
}

/// A field of a new record: given by the caller, or stamped by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Given {
    /// A typed value of the caller.
    Value(MetadataValue),
    /// A reference to another record.
    Reference(RecordName),
    /// A reference to a record of ANOTHER module (a repository, a consent, a result): the host resolves it and refuses an unknown one;
    /// this port does not know the other module's records.
    Foreign(RecordName),
    /// Stamped by the host.
    Stamped(Stamp),
}

/// A record to create.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewRecord {
    /// Its kind.
    pub kind: &'static str,
    /// Its fields, by name.
    pub fields: Vec<(&'static str, Given)>,
    /// The fields that together name it: a second record with the same values is refused (`exists`, M1).
    pub names: &'static [&'static str],
    /// Its owned parts: one typed row each, name unique.
    pub parts: Vec<(String, MetadataValue)>,
}

/// One operation of a unit of work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// Creates a record (its name is returned, in order).
    Create(NewRecord),
    /// Replaces one native field of an existing record (the host's one forward-only write: `state`).
    PutOwn {
        /// The record.
        record: RecordName,
        /// The field.
        field: &'static str,
        /// The value the caller READ and judged: the host refuses the write when the field holds another one now (`moved`), so two
        /// writers that both passed the check cannot both win.
        expect: MetadataValue,
        /// The new value.
        value: MetadataValue,
    },
    /// Sets a reference field that holds nothing yet, to a record of another module (the host refuses an unknown record and a field that
    /// is already set: written once).
    SetOnce {
        /// The record.
        record: RecordName,
        /// The field.
        field: &'static str,
        /// The record it will point at.
        value: RecordName,
    },
    /// Uses up a guard consent (single-use): the host refuses the write when the consent is unknown, was granted for another start than
    /// `start` (seat, workflow, digest, subject, commit) or is already used. It stands in the same write as the `Create` of the run, so the
    /// run begins if and only if the consent is used up.
    UseUp {
        /// The consent record of the guard.
        consent: RecordName,
        /// What the run is started for.
        start: ConsentStart,
    },
}

/// A stored field value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// A typed value.
    Value(MetadataValue),
    /// A reference.
    Reference(RecordName),
}

/// A record as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRecord {
    /// Its name.
    pub name: RecordName,
    /// Its kind.
    pub kind: String,
    /// Its fields, by name.
    pub fields: Vec<(String, Held)>,
    /// Its owned parts.
    pub parts: Vec<(String, MetadataValue)>,
}

impl StoredRecord {
    /// The typed value of a field.
    #[must_use]
    pub fn value(&self, field: &str) -> Option<&MetadataValue> {
        self.fields.iter().find_map(|(n, h)| match h {
            Held::Value(v) if n == field => Some(v),
            _ => None,
        })
    }

    /// The text of a field.
    #[must_use]
    pub fn text(&self, field: &str) -> Option<&str> {
        match self.value(field)? {
            MetadataValue::Text(t) => Some(t),
            _ => None,
        }
    }

    /// The whole number of a field.
    #[must_use]
    pub fn whole(&self, field: &str) -> Option<i64> {
        match self.value(field)? {
            MetadataValue::Whole(n) => Some(*n),
            _ => None,
        }
    }

    /// The record a field points at.
    #[must_use]
    pub fn reference(&self, field: &str) -> Option<&RecordName> {
        self.fields.iter().find_map(|(n, h)| match h {
            Held::Reference(r) if n == field => Some(r),
            _ => None,
        })
    }
}

/// Pattern: Port – the record writes a run's store needs, under the run's own seat (the host judges who may write; this port never does).
pub trait RunRecords {
    /// Applies `ops` as ONE write: all or nothing, in order. Returns the names of the created records, in order. A refusal changes
    /// nothing.
    fn write(&self, ops: Vec<Op>) -> Stored<'_, Vec<RecordName>>;

    /// The record of this name, or `None`.
    fn read<'a>(&'a self, name: &'a RecordName) -> Stored<'a, Option<StoredRecord>>;

    /// Every record of `kind` whose reference field `by` points at `to`, in the order they were created.
    fn referring<'a>(
        &'a self,
        kind: &'a str,
        by: &'a str,
        to: &'a RecordName,
    ) -> Stored<'a, Vec<StoredRecord>>;
}

/// A shared view of a host's records is a host's records too (one host, several stores: a restarted adapter over the same records).
impl<T: RunRecords + ?Sized> RunRecords for &T {
    fn write(&self, ops: Vec<Op>) -> Stored<'_, Vec<RecordName>> {
        (**self).write(ops)
    }

    fn read<'a>(&'a self, name: &'a RecordName) -> Stored<'a, Option<StoredRecord>> {
        (**self).read(name)
    }

    fn referring<'a>(
        &'a self,
        kind: &'a str,
        by: &'a str,
        to: &'a RecordName,
    ) -> Stored<'a, Vec<StoredRecord>> {
        (**self).referring(kind, by, to)
    }
}
