//! First sight on the REAL folder of the flow files (73 flows): the list, the cards of every workflow, the columns. Ignored by default
//! (it needs the checkout of fs-tool-release); run it with `cargo test -p fs-workflow-service --test real_flows -- --ignored`
//! (folder: `$FS_WORKFLOWS` or `/srv/FreeSynergy/fs-tool-release/workflows`).
//!
//! Pattern: Scenario test over the real socket and the real door.
#![cfg(unix)]

mod common;

use std::path::PathBuf;

use common::{check_program_new, count, field, page, with_client};
use fs_workflow_service::{FORM_CARDS, FORM_RECORD, FORM_ROWS};

const REAL: &str = "/srv/FreeSynergy/fs-tool-release/workflows";

/// The real folder: 73 workflows, the counts of the importer, and the three columns filled somewhere.
#[tokio::test(flavor = "current_thread")]
#[ignore = "reads the real folder of fs-tool-release (73 flows); run it with --ignored"]
async fn the_real_flows_are_73() {
    let folder = std::env::var("FS_WORKFLOWS").unwrap_or_else(|_| REAL.to_owned());
    with_client(PathBuf::from(folder), |source| async move {
        let list = page(&source, FORM_ROWS, "", "", 200, None).await.unwrap();
        assert_eq!(list.total, Some(73));
        assert_eq!(list.rows.len(), 73);
        assert_eq!(list.next, "");
        let steps: usize = list
            .rows
            .iter()
            .map(|r| field(r, "stepCount").parse::<usize>().unwrap())
            .sum();
        assert_eq!(steps, 1303, "the steps of the importer report");
        let foreign: usize = list
            .rows
            .iter()
            .map(|r| field(r, "foreignCount").parse::<usize>().unwrap())
            .sum();
        assert_eq!(
            foreign, 2603,
            "the parts without an object of the importer report"
        );
        // every workflow shows its cards, none of them lands nowhere
        let (mut person, mut ai, mut machine, mut other, mut all) = (0, 0, 0, 0, 0);
        for row in &list.rows {
            let scope = format!("workflow:{}", row.0);
            let cards = page(&source, FORM_CARDS, &scope, "", 200, None)
                .await
                .unwrap();
            assert_eq!(
                cards.rows.len().to_string(),
                field(row, "stepCount"),
                "{scope}"
            );
            all += cards.rows.len();
            person += count(&cards, "person");
            ai += count(&cards, "ai");
            machine += count(&cards, "machine");
            other += count(&cards, "other");
        }
        assert_eq!(all, 1303);
        assert_eq!(person + ai + machine + other, all, "no card is dropped");
        assert!(
            person > 0 && ai > 0 && machine > 0,
            "{person}/{ai}/{machine}/{other}"
        );
        eprintln!("cards: person {person}, ai {ai}, machine {machine}, other {other}");
        // an old name finds the workflow
        let one = page(&source, FORM_RECORD, "address-change", "", 0, None)
            .await
            .unwrap();
        assert_eq!(one.rows.len(), 1);
        check_program_new(&source).await;
    })
    .await;
}
