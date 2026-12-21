//! The importer bodies over the layered store (profile shape, own wins), the files it reads, and who may start it.
//!
//! Pattern: Conformance run (the kit rows over the in-memory store) plus scenarios.

use std::path::Path;

use fs_types::CheckedName;
use fs_workflow::WorkflowName;
use fs_workflow_run::kit::MemoryStore;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::*;
use fs_workflow_run::{
    ActionBinding, Imported, Importer, LayerStore, OwnLayer, OwnLayerWriter, ResolvedSource,
    StoreImporter, WorkflowSource, shipped_from_dir,
};

const WORKFLOWS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../workflows");

#[test]
fn rows_hold_for_a_person() {
    let store = MemoryStore::of_person();
    let importer = StoreImporter::over(&store);
    import_keeps_own_layer(&importer, &store);
    import_unchanged_is_unchanged(&importer, &store);
    import_empty_own_is_shipped(&importer, &store);
    import_keeps_foreign_and_body(&importer, &store);
}

#[test]
fn a_run_or_bot_cannot_import_or_write_an_own_layer() {
    let store = MemoryStore::of_bot();
    import_refuses_a_run(&StoreImporter::over(&store), &store);
}

#[test]
fn the_files_of_the_module_import_as_shipped_layers() {
    let files = shipped_from_dir(Path::new(WORKFLOWS), None).expect("a folder");
    assert_eq!(files.layers.len(), 4, "{:?}", files.report);
    assert!(files.layers.iter().all(|l| l.version.is_some()));
    assert!(
        files
            .layers
            .iter()
            .all(|l| ActionBinding::read(&l.workflow).is_some())
    );
    let store = MemoryStore::of_person();
    let importer = StoreImporter::over(&store);
    let first = block_on(importer.import(&files.layers)).expect("imported");
    assert!(first.iter().all(|i| matches!(i, Imported::Added(_))));
    let again = block_on(importer.import(&files.layers)).expect("imported");
    assert!(again.iter().all(|i| matches!(i, Imported::Unchanged(_))));
}

#[test]
fn the_runner_reads_the_resolved_workflow() {
    let store = MemoryStore::of_person();
    let files = shipped_from_dir(Path::new(WORKFLOWS), None).expect("a folder");
    block_on(StoreImporter::over(&store).import(&files.layers)).expect("imported");
    let name = WorkflowName::parse("object-create-direct").expect("a name");
    let own = OwnLayer {
        title: Some(fs_workflow::Shown::Imported(
            <fs_types::Text as fs_types::BasicValue>::parse("Mine").expect("text"),
        )),
        ..OwnLayer::empty()
    };
    block_on(OwnLayerWriter::over(&store).set(&name, own)).expect("a person");
    let source = ResolvedSource::over(&store);
    let read = block_on(source.workflow(&name))
        .expect("read")
        .expect("there");
    assert_eq!(read.title.text(), "Mine");
    let unknown = WorkflowName::parse("ghost").expect("a name");
    assert!(block_on(store.record(&unknown)).expect("read").is_none());
    assert!(block_on(OwnLayerWriter::over(&store).clear(&unknown)).is_err());
}
