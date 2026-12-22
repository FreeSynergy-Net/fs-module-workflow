//! First sight, through the same client the starter and a frontend use (`FormSource` on a real socket, the real door over the
//! real core): the LIST of the workflows, ONE workflow, and its STEPS as cards in the columns person, AI, machine and other.
//!
//! Pattern: Scenario test (given flow files, when a client reads the three forms, then the counts and the columns). The
//! default run reads the three flows of the package (`data/sample`); the real folder is `real_flows.rs`.
#![cfg(unix)]

mod common;

use std::path::Path;

use common::{check_program_new, field, page, with_client};
use fs_workflow_service::FORM_ROWS;

fn sample_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/sample");
    for file in std::fs::read_dir(data).unwrap().flatten() {
        std::fs::copy(file.path(), dir.path().join(file.file_name())).unwrap();
    }
    dir
}

#[tokio::test(flavor = "current_thread")]
async fn the_list_one_workflow_and_its_cards_of_the_sample() {
    let dir = sample_dir();
    with_client(dir.path().to_path_buf(), |source| async move {
        let list = page(&source, FORM_ROWS, "", "", 0, None).await.unwrap();
        assert_eq!(list.total, Some(3));
        let names: Vec<&str> = list.rows.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(
            names,
            ["address-change", "ff-and-tag", "program-new"],
            "file order"
        );
        assert_eq!(field(&list.rows[2], "stepCount"), "62");
        assert_eq!(field(&list.rows[1], "stepCount"), "59");
        assert!(list.rows.iter().all(|r| r.1.is_empty()), "read only");
        // the grouped list: the family is the word before the first dot or hyphen, the status is the runner's own reading
        assert_eq!(field(&list.rows[2], "family"), "program");
        assert!(
            list.rows
                .iter()
                .all(|r| matches!(field(r, "status"), "runnable" | "description-only")),
            "every row says whether it can run"
        );
        // paging with a cursor joins to the list
        let first = page(&source, FORM_ROWS, "", "", 2, None).await.unwrap();
        assert_eq!((first.rows.len(), first.next.as_str()), (2, "2"));
        let rest = page(&source, FORM_ROWS, "", &first.next, 2, None)
            .await
            .unwrap();
        assert_eq!((rest.rows.len(), rest.next.as_str()), (1, ""));
        // the search by name (or title)
        let found = page(&source, FORM_ROWS, "", "", 0, Some("TAG"))
            .await
            .unwrap();
        assert_eq!(
            found.rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
            ["ff-and-tag"]
        );
        let none = page(&source, FORM_ROWS, "", "", 0, Some("zzz-none"))
            .await
            .unwrap();
        assert_eq!(none.rows.len(), 0);
        check_program_new(&source).await;
        // the rows form takes no scope
        assert!(page(&source, FORM_ROWS, "x", "", 0, None).await.is_err());
        // a form this module does not draw is refused
        assert!(page(&source, "tiles@1.1.0", "", "", 0, None).await.is_err());
    })
    .await;
}
