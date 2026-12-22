//! The SHIPPED folder reader (`import_shipped`, proposal B of C3 + Advisor2/3, 22.12.): the system place holds the flow files of
//! every package, each package in its own folder below it, so two packages can never ship the same file name.
//!
//! Rows: files in the root and in a direct subfolder are read; a link (file or folder) is never followed; nothing below a subfolder is
//! read; one owner per flow name (the first file keeps it, the second is refused naming it); the plain `import_dir` stays flat.

#![cfg(unix)]

use std::path::Path;

use fs_workflow_import_swf::{import_dir, import_shipped};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .expect("a fixture")
}

fn put(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Row `shipped.reads-root-and-package-folders`.
#[test]
fn the_root_and_a_package_folder_are_read() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "root.yaml", &fixture("bugfix.yaml"));
    put(
        dir.path(),
        "workflow/other.yaml",
        &fixture("docs-cleanup.yaml"),
    );
    let got = import_shipped(dir.path(), None).expect("folder");
    assert_eq!(got.report.imported, 2, "{:?}", got.report.failed);
    assert_eq!(got.report.failed.len(), 0);
}

/// Row `shipped.flat-reader-unchanged`: the plain reader still reads only the root and names the folder as skipped.
#[test]
fn the_plain_reader_stays_flat() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "root.yaml", &fixture("bugfix.yaml"));
    put(
        dir.path(),
        "workflow/other.yaml",
        &fixture("docs-cleanup.yaml"),
    );
    let got = import_dir(dir.path(), None).expect("folder");
    assert_eq!(got.report.imported, 1);
    assert_eq!(got.report.skipped, ["workflow/other.yaml"]);
}

/// Row `shipped.no-links`: a link to a file and a link to a folder are never followed.
#[test]
fn a_link_is_never_followed() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    put(elsewhere.path(), "other.yaml", &fixture("bugfix.yaml"));
    std::os::unix::fs::symlink(elsewhere.path(), dir.path().join("linked")).unwrap();
    put(
        dir.path(),
        "workflow/ok.yaml",
        &fixture("docs-cleanup.yaml"),
    );
    std::os::unix::fs::symlink(
        elsewhere.path().join("other.yaml"),
        dir.path().join("workflow/via-link.yaml"),
    )
    .unwrap();
    let got = import_shipped(dir.path(), None).expect("folder");
    assert_eq!(got.report.imported, 1, "only the plain file");
    assert_eq!(got.report.failed.len(), 2, "{:?}", got.report.failed);
}

/// Row `shipped.one-level`: a folder below a package folder is not read.
#[test]
fn nothing_below_a_package_folder_is_read() {
    let dir = tempfile::tempdir().unwrap();
    put(
        dir.path(),
        "workflow/deeper/x.yaml",
        &fixture("bugfix.yaml"),
    );
    let got = import_shipped(dir.path(), None).expect("folder");
    assert_eq!(got.report.imported, 0);
    assert_eq!(got.report.failed.len(), 1, "{:?}", got.report.failed);
}

/// Row `shipped.one-owner-per-name`: the same flow name in two files: the first (file-name order) keeps it, the second is refused.
#[test]
fn a_flow_name_has_one_owner() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "a/one.yaml", &fixture("bugfix.yaml"));
    put(dir.path(), "b/two.yaml", &fixture("bugfix.yaml"));
    let got = import_shipped(dir.path(), None).expect("folder");
    assert_eq!(got.workflows.len(), 1);
    assert_eq!(got.report.failed.len(), 1);
    assert!(
        got.report.failed[0].0.starts_with("b/"),
        "{:?}",
        got.report.failed
    );
    assert!(got.report.failed[0].1.contains("already owned"));
}
