//! The folder reader (`import_dir`): files it must refuse, and what the walker keeps of a file.
//!
//! Pattern: Scenario test (given a folder with a good file and bad ones, when it is read, then the bad ones are listed and the
//! rest is imported).

use fs_kernel_types::BasicValue;
use fs_workflow_import_swf::Walker;

#[cfg(unix)]
mod unix {
    use std::path::Path;

    use fs_workflow_import_swf::{FILE_LIMIT_BYTES, import_dir};

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name),
        )
        .expect("a fixture")
    }

    /// Red proof (T1): the alias table goes through the same bounded reader: a link and an oversized file are refused into
    /// `report.failed` with a reason and the import goes on without aliases.
    #[test]
    fn a_bad_alias_table_is_refused_and_the_import_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("good.yaml"), fixture("bugfix.yaml")).unwrap();
        let tables = tempfile::tempdir().unwrap();
        let link = tables.path().join("link.tsv");
        std::os::unix::fs::symlink("/dev/zero", &link).unwrap();
        let big = tables.path().join("big.tsv");
        std::fs::write(
            &big,
            vec![b'#'; usize::try_from(FILE_LIMIT_BYTES).unwrap() + 1],
        )
        .unwrap();
        for tsv in [link, big] {
            let imported = import_dir(dir.path(), Some(&tsv)).expect("folder");
            assert_eq!(imported.report.imported, 1, "{tsv:?}");
            assert_eq!(imported.report.aliases, 0);
            let name = tsv.file_name().unwrap().to_string_lossy().into_owned();
            assert!(
                imported.report.failed.iter().any(|(n, _)| *n == name),
                "{:?}",
                imported.report.failed
            );
        }
    }

    /// Red proof (M1): a file over the limit, a link and a pipe named `*.yaml` are refused into `report.failed` with a reason, the good
    /// file is still imported and nothing hangs.
    #[test]
    fn a_big_file_a_link_and_a_pipe_are_refused_and_the_rest_is_read() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("good.yaml"), fixture("bugfix.yaml")).unwrap();
        let big = vec![b'#'; usize::try_from(FILE_LIMIT_BYTES).unwrap() + 1];
        std::fs::write(dir.path().join("big.yaml"), big).unwrap();
        std::os::unix::fs::symlink("/dev/zero", dir.path().join("link.yaml")).unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(dir.path().join("pipe.yaml"))
            .status()
            .is_ok_and(|s| s.success());
        let imported = import_dir(dir.path(), None).expect("folder");
        let failed: Vec<(&str, &str)> = imported
            .report
            .failed
            .iter()
            .map(|(n, w)| (n.as_str(), w.as_str()))
            .collect();
        assert_eq!(imported.workflows.len(), 1, "{failed:?}");
        assert_eq!(failed.len(), if made { 3 } else { 2 }, "{failed:?}");
        assert!(
            failed
                .iter()
                .any(|(n, w)| *n == "big.yaml" && w.contains("too large"))
        );
        assert!(
            failed
                .iter()
                .any(|(n, w)| *n == "link.yaml" && w.contains("not a regular file"))
        );
    }
}

/// K2: a top-level key outside the model is kept as a foreign part, and the comment lines inside the file are named as left out.
#[test]
fn a_top_level_extra_key_is_kept_and_inner_comments_are_named() {
    let text = "document:\n  dsl: 1.0.3\n  namespace: n\n  name: extra\n  version: 0.0.1\nextra-key:\n  a: 1\ndo:\n  # an inner comment\n  - a:\n      set:\n        x: 1\n";
    let walked = Walker.walk(text, "extra.yaml").expect("walks");
    assert!(
        walked
            .workflow
            .foreign
            .iter()
            .any(|p| p.source().canonical().contains("extra-key")),
        "the extra key is a foreign part"
    );
    assert!(
        walked
            .report
            .left_out
            .iter()
            .any(|l| l.contains("comment line(s) inside the file")),
        "{:?}",
        walked.report.left_out
    );
}
