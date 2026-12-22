//! Pattern: Conformance Kit (table of rows) – the rows about the importer (profile shape): the shipped parent is refreshed, the own
//! layer is never touched, empty = shipped, and only a person starts an import.

use fs_kernel_types::WorkflowName;
use fs_kernel_types::{BasicValue as _, CheckedName, Text};
use fs_workflow::{Shown, Workflow};

use super::exec::block_on;
use crate::{
    Imported, Importer, LayerStore, OwnLayer, OwnLayerWriter, ShippedLayer, ShippedVersion,
    WorkflowRecord,
};

fn name(text: &str) -> WorkflowName {
    WorkflowName::parse(text).expect("a workflow name")
}

fn title(text: &str) -> Shown<Text> {
    Shown::Imported(Text::parse(text).expect("a title"))
}

fn shipped(of: &str, text: &str, version: &str) -> ShippedLayer {
    ShippedLayer {
        workflow: Workflow::new(name(of), title(text)),
        version: Some(ShippedVersion::parse(version).expect("a version")),
    }
}

fn import(importer: &dyn Importer, layers: &[ShippedLayer]) -> Vec<Imported> {
    block_on(importer.import(layers)).expect("the import of a person")
}

fn record(store: &dyn LayerStore, of: &WorkflowName) -> WorkflowRecord {
    block_on(store.record(of))
        .expect("a readable store")
        .expect("a record")
}

fn own_title(store: &dyn LayerStore, of: &WorkflowName, text: &str) {
    let own = OwnLayer {
        title: Some(title(text)),
        ..OwnLayer::empty()
    };
    block_on(OwnLayerWriter::over(store).set(of, own)).expect("a person writes the own layer");
}

/// Row `import.keeps-own-layer`: a re-import with a changed shipped version replaces the shipped parent and never touches the own
/// layer; the resolved workflow is the own one (OWN WINS over shipped), the parent is the new shipped one.
///
/// `store` must be reached by a person, and `importer` must work over it.
///
/// # Panics
/// When the row fails.
pub fn import_keeps_own_layer(importer: &dyn Importer, store: &dyn LayerStore) {
    let of = name("kit-own");
    let said = import(importer, &[shipped("kit-own", "Shipped one", "1")]);
    assert_eq!(
        said,
        [Imported::Added(of.clone())],
        "row import.keeps-own-layer: first import"
    );
    own_title(store, &of, "My own title");
    let said = import(importer, &[shipped("kit-own", "Shipped two", "2")]);
    assert_eq!(
        said,
        [Imported::Refreshed(of.clone())],
        "row import.keeps-own-layer: a new shipped version is not Refreshed"
    );
    let have = record(store, &of);
    assert_eq!(
        have.parent,
        shipped("kit-own", "Shipped two", "2"),
        "row import.keeps-own-layer: the shipped parent was not refreshed"
    );
    assert_eq!(
        have.own.title,
        Some(title("My own title")),
        "row import.keeps-own-layer: the own layer was touched"
    );
    assert_eq!(
        have.resolve().title,
        title("My own title"),
        "row import.keeps-own-layer: own does not win over shipped"
    );
}

/// Row `import.unchanged-is-unchanged`: the same shipped layer again is `Unchanged` and changes nothing.
///
/// # Panics
/// When the row fails.
pub fn import_unchanged_is_unchanged(importer: &dyn Importer, store: &dyn LayerStore) {
    let of = name("kit-same");
    let layer = shipped("kit-same", "Same", "1");
    import(importer, std::slice::from_ref(&layer));
    let before = record(store, &of);
    let said = import(importer, std::slice::from_ref(&layer));
    assert_eq!(
        said,
        [Imported::Unchanged(of.clone())],
        "row import.unchanged-is-unchanged: said"
    );
    assert_eq!(
        record(store, &of),
        before,
        "row import.unchanged-is-unchanged: the record changed"
    );
}

/// Row `import.empty-own-is-shipped`: an empty own layer shows the shipped value again (inherit), also after a refresh.
///
/// # Panics
/// When the row fails.
pub fn import_empty_own_is_shipped(importer: &dyn Importer, store: &dyn LayerStore) {
    let of = name("kit-empty");
    import(importer, &[shipped("kit-empty", "Shipped", "1")]);
    own_title(store, &of, "Own");
    block_on(OwnLayerWriter::over(store).clear(&of)).expect("a person clears the own layer");
    let have = record(store, &of);
    assert!(
        have.own.is_empty(),
        "row import.empty-own-is-shipped: the own layer is not empty"
    );
    assert_eq!(
        have.resolve(),
        have.parent.workflow,
        "row import.empty-own-is-shipped: the shipped workflow does not show again"
    );
}

/// Row `import.keeps-foreign-and-body`: `foreignCount` is the shipped one and the body stays empty, with or without an own layer.
///
/// # Panics
/// When the row fails.
pub fn import_keeps_foreign_and_body(importer: &dyn Importer, store: &dyn LayerStore) {
    let of = name("kit-foreign");
    let walked = fs_workflow_import_swf::Walker
        .walk(
            "document:\n  name: kit-foreign\n  title: Foreign\nextra: 1\ndo: []\n",
            "kit",
        )
        .expect("a workflow with a part that has no object");
    let layer = ShippedLayer {
        workflow: walked.workflow,
        version: None,
    };
    assert!(
        layer.workflow.foreign_count() > 0,
        "the row needs a foreign part"
    );
    import(importer, std::slice::from_ref(&layer));
    own_title(store, &of, "Own");
    let resolved = record(store, &of).resolve();
    assert_eq!(
        resolved.foreign_count(),
        layer.workflow.foreign_count(),
        "row import.keeps-foreign-and-body: foreignCount is not the shipped one"
    );
    assert_eq!(
        *resolved.body(),
        *layer.workflow.body(),
        "row import.keeps-foreign-and-body: body"
    );
}

/// Row `import.refuses-a-run`: when the link is a run, a bot or an AI seat, the import is refused and nothing is kept.
///
/// `importer` works over a `store` that is NOT reached by a person.
///
/// # Panics
/// When the row fails.
pub fn import_refuses_a_run(importer: &dyn Importer, store: &dyn LayerStore) {
    let of = name("kit-run");
    let refused = block_on(importer.import(&[shipped("kit-run", "Nope", "1")]));
    assert!(
        refused.is_err(),
        "row import.refuses-a-run: the import of a run was accepted"
    );
    assert!(
        block_on(store.record(&of)).expect("readable").is_none(),
        "row import.refuses-a-run: a record was kept"
    );
    let own = block_on(OwnLayerWriter::over(store).set(&of, OwnLayer::empty()));
    assert!(
        own.is_err(),
        "row import.refuses-a-run: a run wrote an own layer"
    );
}
