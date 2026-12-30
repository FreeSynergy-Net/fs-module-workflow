//! Pattern: Fake – an in-memory [`RunRecords`] that judges like the host: one write is all or nothing, `Stamped` fields are the host's
//! (never the caller's), a sequence has no gap, a name made of fields is unique, and a switch makes the next write fail.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::cell::{Cell, RefCell};

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_workflow::MetadataValue;

use crate::kit::ConsentBook;
use crate::{ConsentStart, Given, Held, Op, RecordName, RunRecords, Stamp, Stored, StoredRecord};

/// The fake host records.
#[derive(Default)]
pub struct MemoryRunRecords {
    records: RefCell<Vec<StoredRecord>>,
    next: Cell<u64>,
    /// Refuse every write from the n-th (counted from 1, 0 = never).
    pub fail_write_from: Cell<usize>,
    writes: Cell<usize>,
    consents: RefCell<ConsentBook>,
}

fn refused(detail: &str) -> Refusal {
    Refusal::saying(&kinds::FORBIDDEN, detail)
}

impl MemoryRunRecords {
    /// How many writes were asked so far (a unit of work counts once).
    #[must_use]
    pub fn writes(&self) -> usize {
        self.writes.get()
    }

    /// Every record, in creation order.
    #[must_use]
    pub fn all(&self) -> Vec<StoredRecord> {
        self.records.borrow().clone()
    }

    /// The guard grants a consent for exactly one start (the fake's stand-in for the guard's own record).
    pub fn grant(&self, consent: &str, start: ConsentStart) {
        self.consents.borrow_mut().grant(consent, start);
    }

    fn create(
        &self,
        into: &mut Vec<StoredRecord>,
        new: &crate::NewRecord,
    ) -> Result<RecordName, Refusal> {
        let mut fields = Vec::new();
        for (name, given) in &new.fields {
            let held = match given {
                Given::Value(v) => Held::Value(v.clone()),
                Given::Reference(r) => {
                    if !into.iter().any(|x| &x.name == r) {
                        return Err(refused("unknown-reference"));
                    }
                    Held::Reference(r.clone())
                }
                Given::Foreign(r) => Held::Reference(r.clone()),
                Given::Stamped(Stamp::Now) => Held::Value(MetadataValue::Whole(0)),
                Given::Stamped(Stamp::Initiator) => {
                    Held::Value(MetadataValue::Text("initiator".into()))
                }
                Given::Stamped(Stamp::Sequence { within }) => {
                    let group = new
                        .fields
                        .iter()
                        .find_map(|(n, g)| match g {
                            Given::Reference(r) if n == within => Some(r),
                            _ => None,
                        })
                        .ok_or_else(|| refused("sequence-without-group"))?;
                    let highest = into
                        .iter()
                        .filter(|x| x.kind == new.kind && x.reference(within) == Some(group))
                        .filter_map(|x| x.whole(name))
                        .max()
                        .unwrap_or(0);
                    Held::Value(MetadataValue::Whole(highest + 1))
                }
            };
            fields.push(((*name).to_owned(), held));
        }
        let record = StoredRecord {
            name: RecordName::of(&format!("rec-{}", into.len() + 1)),
            kind: new.kind.to_owned(),
            fields,
            parts: new.parts.clone(),
        };
        let key = |r: &StoredRecord| -> Vec<Option<Held>> {
            new.names
                .iter()
                .map(|n| {
                    r.fields
                        .iter()
                        .find(|(f, _)| f == n)
                        .map(|(_, h)| h.clone())
                })
                .collect()
        };
        if !new.names.is_empty()
            && into
                .iter()
                .any(|x| x.kind == new.kind && key(x) == key(&record))
        {
            return Err(refused("exists"));
        }
        let name = record.name.clone();
        into.push(record);
        self.next.set(self.next.get() + 1);
        Ok(name)
    }
}

impl RunRecords for MemoryRunRecords {
    fn write(&self, ops: Vec<Op>) -> Stored<'_, Vec<RecordName>> {
        Box::pin(async move {
            self.writes.set(self.writes.get() + 1);
            let from = self.fail_write_from.get();
            if from != 0 && self.writes.get() >= from {
                return Err(refused("the host refuses"));
            }
            // all or nothing: work on a copy and keep it only when every operation went through
            let mut copy = self.records.borrow().clone();
            let mut book = self.consents.borrow().clone();
            let mut made = Vec::new();
            for op in &ops {
                match op {
                    Op::Create(new) => made.push(self.create(&mut copy, new)?),
                    Op::SetOnce {
                        record,
                        field,
                        value,
                    } => {
                        let found = copy
                            .iter_mut()
                            .find(|x| &x.name == record)
                            .ok_or_else(|| Refusal::saying(&kinds::NOT_FOUND, "no such record"))?;
                        if found.fields.iter().any(|(n, _)| n == field) {
                            return Err(refused("already-set"));
                        }
                        found
                            .fields
                            .push(((*field).to_owned(), Held::Reference(value.clone())));
                    }
                    Op::UseUp { consent, start } => book.use_up(consent, start)?,
                    Op::PutOwn {
                        record,
                        field,
                        expect,
                        value,
                    } => {
                        let found = copy
                            .iter_mut()
                            .find(|x| &x.name == record)
                            .ok_or_else(|| Refusal::saying(&kinds::NOT_FOUND, "no such record"))?;
                        let held = Held::Value(value.clone());
                        match found.fields.iter_mut().find(|(n, _)| n == field) {
                            Some((_, slot)) if *slot != Held::Value(expect.clone()) => {
                                return Err(refused("moved"));
                            }
                            Some((_, slot)) => *slot = held,
                            None => return Err(refused("no such field")),
                        }
                    }
                }
            }
            *self.records.borrow_mut() = copy;
            *self.consents.borrow_mut() = book;
            Ok(made)
        })
    }

    fn read<'a>(&'a self, name: &'a RecordName) -> Stored<'a, Option<StoredRecord>> {
        Box::pin(async move {
            Ok(self
                .records
                .borrow()
                .iter()
                .find(|x| &x.name == name)
                .cloned())
        })
    }

    fn referring<'a>(
        &'a self,
        kind: &'a str,
        by: &'a str,
        to: &'a RecordName,
    ) -> Stored<'a, Vec<StoredRecord>> {
        Box::pin(async move {
            Ok(self
                .records
                .borrow()
                .iter()
                .filter(|x| x.kind == kind && x.reference(by) == Some(to))
                .cloned()
                .collect())
        })
    }
}
