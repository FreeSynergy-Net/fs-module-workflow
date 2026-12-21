//! Install, the own layer, refresh and who may write which layer (against fakes).

mod common;

use common::*;

#[test]
fn install_imports_every_shipped_workflows_as_shipped_records() {
    let shelf = FakeShelf::default();
    let done = block_on(install_package(&shelf, who(Actor::Bot), &package(), None)).expect("ok");
    let mut added: Vec<_> = done
        .imported
        .iter()
        .map(|i| match i {
            Imported::Added(n) => n.as_str().to_owned(),
            other => panic!("not added: {other:?}"),
        })
        .collect();
    added.sort();
    assert_eq!(added, SHIPPED);
    for of in SHIPPED {
        let record = block_on(WorkflowShelf::over(&shelf).get(&name(of)))
            .expect("reads")
            .expect("kept");
        assert!(record.own.is_empty(), "{of}: no own layer after an install");
    }
}

#[test]
fn a_person_edit_lands_in_the_own_layer_and_wins() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let store = LinkStore::over_link(&shelf, who(Actor::Person));
    block_on(OwnLayerWriter::over(&store).set(&name(FOUR[0]), own_title("My create")))
        .expect("a person writes");
    assert!(title_of(&shelf, FOUR[0]).contains("My create"));
    let record = block_on(WorkflowShelf::over(&shelf).get(&name(FOUR[0])))
        .unwrap()
        .unwrap();
    assert!(!record.own.is_empty(), "the edit is in the own layer");
    assert!(
        !format!("{:?}", record.parent.workflow.title).contains("My create"),
        "the shipped layer is untouched"
    );
    block_on(OwnLayerWriter::over(&store).clear(&name(FOUR[0]))).expect("clears");
    assert!(
        !title_of(&shelf, FOUR[0]).contains("My create"),
        "empty own = back to shipped"
    );
}

#[test]
fn a_refresh_keeps_the_own_layer() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let store = LinkStore::over_link(&shelf, who(Actor::Person));
    block_on(OwnLayerWriter::over(&store).set(&name(FOUR[0]), own_title("Mine")))
        .expect("a person writes");
    let again = block_on(install_package(&shelf, who(Actor::Bot), &package(), None)).expect("ok");
    assert!(
        again
            .imported
            .iter()
            .all(|i| matches!(i, Imported::Unchanged(_)))
    );
    let next = block_on(install_package(
        &shelf,
        who(Actor::Bot),
        &changed_package(),
        None,
    ))
    .expect("ok");
    assert!(
        next.imported
            .iter()
            .any(|i| matches!(i, Imported::Refreshed(n) if n.as_str() == FOUR[0])),
        "{:?}",
        next.imported
    );
    assert!(
        title_of(&shelf, FOUR[0]).contains("Mine"),
        "own still wins after the refresh"
    );
    let record = block_on(WorkflowShelf::over(&shelf).get(&name(FOUR[0])))
        .unwrap()
        .unwrap();
    assert!(
        record
            .parent
            .version
            .as_ref()
            .map(|v| format!("{v:?}"))
            .unwrap_or_default()
            .contains("0.0.2"),
        "the parent is the new one"
    );
}

#[test]
fn a_bot_or_ai_seat_cannot_write_either_layer() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let store = LinkStore::over_link(&shelf, who(Actor::Bot));
    assert!(block_on(OwnLayerWriter::over(&store).set(&name(FOUR[0]), own_title("x"))).is_err());
    let layers = fs_workflow_run::shipped_from_dir(Path::new(WORKFLOWS), None)
        .expect("reads")
        .layers;
    assert!(
        block_on(StoreImporter::over(&store).import(&layers)).is_err(),
        "no shipped refresh over a bot link"
    );
    let record = block_on(WorkflowShelf::over(&shelf).get(&name(FOUR[0])))
        .unwrap()
        .unwrap();
    assert!(record.own.is_empty());
}

#[test]
fn a_client_link_has_no_install_role_and_install_never_writes_own() {
    // There is no constructor of a store with a role: a link store has the role of its own identity only. A bot link, whatever it
    // wants, refreshes nothing (above); the install path refreshes the shipped layer under a bot-labelled seat and leaves a
    // person's own layer alone (here: after the person wrote, a changed package does not touch it).
    let shelf = FakeShelf::default();
    installed(&shelf);
    let store = LinkStore::over_link(&shelf, who(Actor::Person));
    block_on(OwnLayerWriter::over(&store).set(&name(FOUR[1]), own_title("Kept"))).expect("ok");
    block_on(install_package(
        &shelf,
        who(Actor::Bot),
        &changed_package(),
        None,
    ))
    .expect("ok");
    let record = block_on(WorkflowShelf::over(&shelf).get(&name(FOUR[1])))
        .unwrap()
        .unwrap();
    assert!(!record.own.is_empty());
}

#[test]
fn the_shelf_lists_the_installed_names_in_a_stable_order() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let listed: Vec<String> = block_on(WorkflowShelf::over(&shelf).names())
        .expect("lists")
        .iter()
        .map(|n| n.as_str().to_owned())
        .collect();
    let mut expected: Vec<String> = SHIPPED.iter().map(|n| (*n).to_owned()).collect();
    expected.sort();
    assert_eq!(listed, expected);
}
