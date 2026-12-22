//! The checks of the workflow `program-new` (62 steps: 13 person, 14 AI, 35 machine), shared by the sample and the real folder.
#![allow(dead_code)]

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_workflow_service::{FORM_CARDS, FORM_RECORD};

use super::{count, field, page};

/// One workflow, its cards and the refusals, read through the client.
pub async fn check_program_new(source: &form_source::Client) {
    // the single record: title, counts, the comment block as content
    let one = page(source, FORM_RECORD, "program-new", "", 0, None)
        .await
        .unwrap();
    assert_eq!(one.rows.len(), 1);
    let row = &one.rows[0];
    assert_eq!(row.0, "program-new");
    assert_eq!(
        field(row, "title"),
        "Build a new program from the test question to the user acceptance"
    );
    assert_eq!(field(row, "stepCount"), "62");
    assert!(
        field(row, "content").contains("New program"),
        "the comment block is the content"
    );
    assert!(row.1.is_empty(), "read only: the record offers no command");
    // the cards: one column each for person, AI and machine, by the actor of the file
    let cards = page(source, FORM_CARDS, "workflow:program-new", "", 0, None)
        .await
        .unwrap();
    assert_eq!(cards.total, Some(62));
    assert_eq!(
        (
            count(&cards, "person"),
            count(&cards, "ai"),
            count(&cards, "machine"),
            count(&cards, "other")
        ),
        (13, 14, 35, 0)
    );
    assert!(cards.may.is_empty(), "read only: no move, create or remove");
    let by_id = |id: &str| cards.rows.iter().find(|r| r.0 == id).unwrap();
    let ai = by_id("program-new/whose-data");
    assert_eq!(
        (field(ai, "column"), field(ai, "columnLabel")),
        ("ai", "step.column.ai")
    );
    assert_eq!(field(ai, "kindWord"), "call");
    assert_eq!(field(ai, "actorType"), "Service");
    assert!(field(ai, "call").starts_with("classify-ai:"));
    assert_eq!(field(ai, "botSeat"), "program-new.wessen-daten");
    assert_eq!(
        field(by_id("program-new/reference-dossier"), "column"),
        "person"
    );
    assert_eq!(
        field(by_id("program-new/outcome-check"), "column"),
        "machine"
    );
    // the order is the order of the file
    let positions: Vec<usize> = cards
        .rows
        .iter()
        .map(|r| field(r, "position").parse().unwrap())
        .collect();
    assert_eq!(positions, (0..62).collect::<Vec<_>>());
    // an unknown workflow and a bad scope are refused with a reason
    assert!(
        page(source, FORM_CARDS, "workflow:nothing", "", 0, None)
            .await
            .is_err()
    );
    assert!(
        page(source, FORM_CARDS, "program-new", "", 0, None)
            .await
            .is_err()
    );
    // the empty scope is every workflow, one lane each
    let all = page(source, FORM_CARDS, "", "", 1, None).await.unwrap();
    assert_eq!(
        (all.rows.len(), all.next.as_str()),
        (1, "1"),
        "more cards follow"
    );
    assert_ne!(field(&all.rows[0], "workflow"), "");
    assert!(
        page(source, FORM_RECORD, "nothing", "", 0, None)
            .await
            .is_err()
    );
}
