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

/// Row `shipped.one-owner-per-name` (A2 W-a): the same flow name in two files refuses BOTH, whatever the order of the folders, and each
/// refusal names every file that brings it.
#[test]
fn a_shared_flow_name_is_refused_for_every_file() {
    for (first, second) in [("a/one.yaml", "b/two.yaml"), ("b/one.yaml", "a/two.yaml")] {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), first, &fixture("bugfix.yaml"));
        put(dir.path(), second, &fixture("bugfix.yaml"));
        put(dir.path(), "c/other.yaml", &fixture("docs-cleanup.yaml"));
        let got = import_shipped(dir.path(), None).expect("folder");
        assert_eq!(got.workflows.len(), 1, "only the other flow stays");
        assert_eq!(got.report.imported, 1);
        assert_eq!(got.report.failed.len(), 2, "{:?}", got.report.failed);
        for (_, why) in &got.report.failed {
            assert!(why.contains(first) && why.contains(second), "{why}");
        }
    }
}

/// Row `shipped.unreadable-package-folder` (A2 W-b): a package folder that cannot be read is a failed line.
#[test]
fn an_unreadable_package_folder_is_a_failed_line() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "locked/x.yaml", &fixture("bugfix.yaml"));
    let locked = dir.path().join("locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let got = import_shipped(dir.path(), None).expect("folder");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if got.report.imported == 0 {
        assert_eq!(got.report.failed.len(), 1, "{:?}", got.report.failed);
    }
}
