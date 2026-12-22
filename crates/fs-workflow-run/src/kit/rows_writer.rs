//! Pattern: Conformance Kit (table of rows) – the rows about WHO may write which layer: the install identity refreshes the shipped
//! layer only, a person writes both, nobody else writes either (floor: stricter yes, weaker never).
//!
//! Each row takes a store reached under the identity it is about; the importer is built over it here (the same door as in
//! production).

use fs_kernel_types::WorkflowName;
use fs_kernel_types::{BasicValue as _, CheckedName, Text};
use fs_workflow::{Shown, Workflow};

use super::exec::block_on;
use crate::{
    Imported, Importer, LayerStore, OwnLayer, OwnLayerWriter, ShippedLayer, ShippedVersion,
    StoreImporter, WorkflowRecord,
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

fn own(text: &str) -> OwnLayer {
    OwnLayer {
        title: Some(title(text)),
        ..OwnLayer::empty()
    }
}

/// Row `writer.installer-refreshes-shipped-only`: under the install identity the import adds and refreshes the SHIPPED layer, keeps a
/// person's own layer untouched, and every attempt to write the OWN layer is refused (nothing changes).
///
/// `store` is reached under the install identity; the row puts the person's own layer in with the raw `keep` of the port, as a
/// person's edit would have left it.
///
/// # Panics
/// When the row fails.
pub fn writer_installer_refreshes_shipped_only(store: &dyn LayerStore) {
    let of = name("kit-writer-inst");
    let importer = StoreImporter::over(store);
    let said = block_on(importer.import(&[shipped("kit-writer-inst", "One", "1")]))
        .expect("row writer.installer-refreshes-shipped-only: the install identity was refused");
    assert_eq!(
        said,
        [Imported::Added(of.clone())],
        "row writer.installer-refreshes-shipped-only: added"
    );
    let mut kept = block_on(store.record(&of))
        .expect("readable")
        .expect("a record");
    kept.own = own("Mine");
    block_on(store.keep(&of, kept)).expect("a raw keep of the port");
    let said = block_on(importer.import(&[shipped("kit-writer-inst", "Two", "2")]))
        .expect("row writer.installer-refreshes-shipped-only: the refresh was refused");
    assert_eq!(
        said,
        [Imported::Refreshed(of.clone())],
        "row writer.installer-refreshes-shipped-only: refreshed"
    );
    let have = block_on(store.record(&of))
        .expect("readable")
        .expect("a record");
    assert_eq!(
        have.parent,
        shipped("kit-writer-inst", "Two", "2"),
        "row writer.installer-refreshes-shipped-only: the shipped layer was not refreshed"
    );
    assert_eq!(
        have.own,
        own("Mine"),
        "row writer.installer-refreshes-shipped-only: the own layer was touched"
    );
    let writer = OwnLayerWriter::over(store);
    assert!(
        block_on(writer.set(&of, own("Installer"))).is_err(),
        "row writer.installer-refreshes-shipped-only: the install identity wrote an own layer"
    );
    assert!(
        block_on(writer.clear(&of)).is_err(),
        "row writer.installer-refreshes-shipped-only: the install identity cleared an own layer"
    );
    let after = block_on(store.record(&of))
        .expect("readable")
        .expect("a record");
    assert_eq!(
        after.own,
        own("Mine"),
        "row writer.installer-refreshes-shipped-only: a refused write changed the record"
    );
}

/// Row `writer.person-writes-own`: a person refreshes the shipped layer and writes the own layer.
///
/// `store` is reached by a person.
///
/// # Panics
/// When the row fails.
pub fn writer_person_writes_own(store: &dyn LayerStore) {
    let of = name("kit-writer-person");
    block_on(StoreImporter::over(store).import(&[shipped("kit-writer-person", "One", "1")]))
        .expect("row writer.person-writes-own: a person was refused the import");
    block_on(OwnLayerWriter::over(store).set(&of, own("Mine")))
        .expect("row writer.person-writes-own: a person was refused the own layer");
    let have = block_on(store.record(&of))
        .expect("readable")
        .expect("a record");
    assert_eq!(
        have.own,
        own("Mine"),
        "row writer.person-writes-own: the own layer was not kept"
    );
}

/// Row `writer.nobody-else-writes`: a run, a bot or an AI seat neither refreshes the shipped layer nor writes the own layer, and
/// nothing is kept (also when a record exists already: the row puts it in with the raw `keep` of the port).
///
/// `store` is reached by something that is neither a person nor the install identity.
///
/// # Panics
/// When the row fails.
pub fn writer_nobody_else_writes(store: &dyn LayerStore) {
    let of = name("kit-writer-nobody");
    let first = shipped("kit-writer-nobody", "One", "1");
    block_on(store.keep(&of, WorkflowRecord::shipped(first.clone())))
        .expect("a raw keep of the port");
    assert!(
        block_on(StoreImporter::over(store).import(&[shipped("kit-writer-nobody", "Two", "2")]))
            .is_err(),
        "row writer.nobody-else-writes: a refresh was accepted"
    );
    assert!(
        block_on(OwnLayerWriter::over(store).set(&of, own("Mine"))).is_err(),
        "row writer.nobody-else-writes: an own layer was accepted"
    );
    let have = block_on(store.record(&of))
        .expect("readable")
        .expect("a record");
    assert_eq!(
        have.parent, first,
        "row writer.nobody-else-writes: the shipped layer changed"
    );
    assert!(
        have.own.is_empty(),
        "row writer.nobody-else-writes: the own layer changed"
    );
}
