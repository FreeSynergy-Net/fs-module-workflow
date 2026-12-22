//! The default (shipped) place holds one folder per package that ships flows: the service lists their flows (W1 with proposal B).

use std::path::Path;

use fs_workflow_service::{Library, Sources};

const FLOW: &str = "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: shipped.flow\n  version: 0.0.1\ndo:\n  - one:\n      call: act:1.0.0@fs\n";

fn put(root: &Path, name: &str) {
    let path = root.join("workflows").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, FLOW).unwrap();
}

/// Row `service.named-folder-stays-flat`: a folder the caller names is read flat (a developer's own folder).
#[test]
fn a_named_folder_is_read_flat() {
    let anchor = tempfile::tempdir().unwrap();
    put(anchor.path(), "workflow/shipped.flow.yaml");
    let named = Sources::new(anchor.path().join("workflows"));
    let library = Library::load(&named).expect("reads");
    assert_eq!(library.workflows().len(), 0);
}
