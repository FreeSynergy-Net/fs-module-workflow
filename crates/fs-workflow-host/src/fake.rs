//! Pattern: Fake (Test Double) – an in-memory shelf and a door that judges like the host, for the tests only (feature `fake`).

use std::cell::RefCell;
use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{
    Applied, CommandFacts, Context, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_kernel_interfaces::object::{Command, CommandKey, Dispatch, KindName, Node, Reply, TreeAsk};
use fs_kernel_types::CheckedName as _;
use fs_object_host::{Layer, LayeredRecord, RecordName, RecordShelf, ShelfFuture, ShippedShelf};
use fs_record_words::Fields;

/// Pattern: Fake – records in memory, both ports of the host's shelf with the rules of its kit: `(kind, name, layer)` unique, a
/// write replaces one layer, an empty own write drops the own row, `names` sorted.
#[derive(Default)]
pub struct FakeShelf {
    records: RefCell<BTreeMap<(String, String), LayeredRecord>>,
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

    fn key(kind: &KindName, name: &RecordName) -> (String, String) {
        (kind.as_str().to_owned(), name.as_str().to_owned())
    }

    fn write(&self, kind: &KindName, name: &RecordName, layer: Layer, fields: Fields) {
        let key = Self::key(kind, name);
        let mut records = self.records.borrow_mut();
        let have = records.remove(&key).unwrap_or_default();
        let kept = have.with(layer, fields);
        if kept.layer(Layer::Shipped).is_empty() && kept.layer(Layer::Own).is_empty() {
            return;
        }
        records.insert(key, kept);
    }
}

impl RecordShelf for FakeShelf {
    fn get<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
    ) -> ShelfFuture<'a, Option<LayeredRecord>> {
        Box::pin(async move { Ok(self.records.borrow().get(&Self::key(kind, name)).cloned()) })
    }

    fn put_own<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
        fields: Fields,
    ) -> ShelfFuture<'a, ()> {
        Box::pin(async move {
            self.write(kind, name, Layer::Own, fields);
            Ok(())
        })
    }

    fn names<'a>(&'a self, kind: &'a KindName) -> ShelfFuture<'a, Vec<RecordName>> {
        Box::pin(async move {
            let records = self.records.borrow();
            Ok(records
                .keys()
                .filter(|(of, _)| of == kind.as_str())
                .filter_map(|(_, name)| RecordName::parse(name).ok())
                .collect())
        })
    }
}

impl ShippedShelf for FakeShelf {
    fn put_shipped<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
        fields: Fields,
    ) -> ShelfFuture<'a, ()> {
        Box::pin(async move {
            self.write(kind, name, Layer::Shipped, fields);
            Ok(())
        })
    }

    fn remove_shipped<'a>(
        &'a self,
        kind: &'a KindName,
        name: &'a RecordName,
    ) -> ShelfFuture<'a, ()> {
        Box::pin(async move {
            let shipped = self
                .records
                .borrow()
                .get(&Self::key(kind, name))
                .is_some_and(|r| !r.layer(Layer::Shipped).is_empty());
            if !shipped {
                return Err(Refusal::saying(&kinds::UNKNOWN_RECORD, "not-shipped"));
            }
            self.write(kind, name, Layer::Shipped, Fields::new());
            Ok(())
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
        ("clone", "Create"),
        ("link", "Add"),
        ("unlink", "Remove"),
        ("archive", "Update"),
        ("unarchive", "Update"),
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
