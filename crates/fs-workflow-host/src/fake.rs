//! Pattern: Fake (Test Double) – an in-memory shelf and a door that judges like the host, for the tests only (feature `fake`).

use std::cell::RefCell;
use std::collections::BTreeMap;

use fs_interfaces::module::{
    Applied, CommandFacts, Context, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_interfaces::object::{Command, CommandKey, Dispatch, KindName, Node, Reply, TreeAsk};
use fs_types::CheckedName;
use fs_workflow::WorkflowName;
use fs_workflow_run::{Stored, WorkflowRecord};

use crate::RecordShelf;

/// Pattern: Fake – records in memory.
#[derive(Default)]
pub struct FakeShelf {
    records: RefCell<BTreeMap<String, WorkflowRecord>>,
}

impl FakeShelf {
    /// How many records the shelf holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.records.borrow().len()
    }

    /// Whether the shelf is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.borrow().is_empty()
    }
}

impl RecordShelf for FakeShelf {
    fn get<'a>(&'a self, name: &'a WorkflowName) -> Stored<'a, Option<WorkflowRecord>> {
        Box::pin(async move { Ok(self.records.borrow().get(name.as_str()).cloned()) })
    }

    fn put<'a>(&'a self, name: &'a WorkflowName, record: WorkflowRecord) -> Stored<'a, ()> {
        Box::pin(async move {
            self.records
                .borrow_mut()
                .insert(name.as_str().to_owned(), record);
            Ok(())
        })
    }

    fn names(&self) -> Stored<'_, Vec<WorkflowName>> {
        Box::pin(async move {
            let mut names: Vec<String> = self.records.borrow().keys().cloned().collect();
            names.sort();
            Ok(names
                .iter()
                .filter_map(|n| WorkflowName::parse(n).ok())
                .collect())
        })
    }
}

/// The generated words of the kind `Workflow` as the host declares them TODAY: every one for people in person only (the host's
/// `audience_of`, fail closed). Built here with the same call because the host crate is not a dependency.
///
/// # Panics
/// Never: the keys are fixed and valid.
#[must_use]
pub fn host_declaration() -> Declaration {
    let kind = KindName::parse("Workflow").expect("a kind");
    let words = [
        ("create", "Create"),
        ("update", "Update"),
        ("delete", "Delete"),
        ("restore", "Update"),
    ];
    Declaration::of(
        words
            .iter()
            .map(|(word, activity)| {
                CommandFacts::new(
                    CommandKey::parse(&format!("workflow.{word}")).expect("a key"),
                    kind.clone(),
                    activity,
                )
                .for_people_only()
            })
            .collect(),
    )
    .expect("a declaration")
}

/// Pattern: Fake (Remote Proxy) – the door of the host as seen over one link: it admits by the declaration and the identity of the
/// link (the same `Declaration::admit` the real door calls), then notes what it applied. It never mints an identity: the test hands one in.
pub struct FakeDoor {
    who: Context,
    declaration: Declaration,
    /// The commands the door applied, in order.
    pub applied: RefCell<Vec<Command>>,
}

impl FakeDoor {
    /// The door over the link of `who`.
    #[must_use]
    pub fn for_link(who: Context, declaration: Declaration) -> Self {
        Self {
            who,
            declaration,
            applied: RefCell::default(),
        }
    }
}

impl Dispatch for FakeDoor {
    fn send(&self, command: Command) -> Reply<'_, Applied> {
        Box::pin(async move {
            self.declaration.admit(&command.what.command, &self.who)?;
            let mut done = Applied::default();
            done.record = format!("record-{}", self.applied.borrow().len() + 1);
            self.applied.borrow_mut().push(command);
            Ok(done)
        })
    }

    fn page<'a>(&'a self, _kind: &'a KindName, _query: PageQuery) -> Reply<'a, Page> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "page")) })
    }

    fn tree(&self, _ask: TreeAsk) -> Reply<'_, Node> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "tree")) })
    }
}
