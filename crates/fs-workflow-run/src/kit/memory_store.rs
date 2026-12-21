//! Pattern: Fake (Test Double) – an in-memory [`LayerStore`] whose link is a person or a bot.

use std::cell::RefCell;
use std::collections::BTreeMap;

use fs_interfaces::module::{Actor, Caller, Context};
use fs_types::{BasicValue, CheckedName, PersonArt, PersonRef, Reference};
use fs_workflow::WorkflowName;

use crate::{LayerStore, Stored, WorkflowRecord};

/// Pattern: Fake – records in memory, the identity of the link as given.
pub struct MemoryStore {
    who: Context,
    records: RefCell<BTreeMap<String, WorkflowRecord>>,
}

fn context(actor: Actor) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    let person = PersonRef {
        id: Reference::parse("https://example.org/ada").expect("a reference"),
        art: PersonArt::Person,
        abzug: None,
    };
    Context::from_connection(caller, actor, person)
}

impl MemoryStore {
    /// A store reached by a person in person.
    #[must_use]
    pub fn of_person() -> Self {
        Self::acting(Actor::Person)
    }

    /// A store reached by a bot (a run or an AI seat).
    #[must_use]
    pub fn of_bot() -> Self {
        Self::acting(Actor::Bot)
    }

    fn acting(actor: Actor) -> Self {
        Self {
            who: context(actor),
            records: RefCell::default(),
        }
    }
}

impl LayerStore for MemoryStore {
    fn who(&self) -> &Context {
        &self.who
    }

    fn record<'a>(&'a self, name: &'a WorkflowName) -> Stored<'a, Option<WorkflowRecord>> {
        Box::pin(async move { Ok(self.records.borrow().get(name.as_str()).cloned()) })
    }

    fn keep<'a>(&'a self, name: &'a WorkflowName, record: WorkflowRecord) -> Stored<'a, ()> {
        Box::pin(async move {
            self.records
                .borrow_mut()
                .insert(name.as_str().to_owned(), record);
            Ok(())
        })
    }
}
