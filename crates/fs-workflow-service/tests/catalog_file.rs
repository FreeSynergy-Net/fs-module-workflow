//! `catalog/types.bin` is the type catalog of the module in the wire form of `types.capnp`: the file equals what the code
//! writes, and reads back. `FS_BLESS=1 cargo test -p fs-workflow-service --test catalog_file` renews the file.
//!
//! Pattern: Golden file test (as the planning module).

use std::path::PathBuf;

use fs_workflow_service::{STEP, WORKFLOW, read_type_catalog, type_catalog_bytes};

fn file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/types.bin")
}

#[test]
fn the_file_is_what_the_code_writes_and_reads_back() {
    let bytes = type_catalog_bytes();
    if std::env::var_os("FS_BLESS").is_some() {
        std::fs::write(file(), &bytes).expect("catalog/types.bin is written");
    }
    let on_disk =
        std::fs::read(file()).expect("catalog/types.bin is missing: FS_BLESS=1 creates it");
    assert_eq!(
        on_disk, bytes,
        "catalog/types.bin differs from the catalog of the code: FS_BLESS=1 renews it"
    );
    let registry = read_type_catalog(&on_disk).expect("the file reads");
    assert_eq!(registry.len(), 2);
    let names: Vec<_> = [WORKFLOW, STEP]
        .iter()
        .filter_map(|n| registry.get(n))
        .collect();
    assert_eq!(names.len(), 2, "both types are in the catalog");
}
