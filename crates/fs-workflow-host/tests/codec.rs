//! Pattern: Conformance test – the codec between a workflow record and the two layers of the host's layered record.

mod common;

use common::*;
use fs_object_host::{Layer, RecordName, RecordShelf, ShippedShelf, Source};
use fs_workflow_run::shipped_from_dir;

fn host_name(of: &str) -> RecordName {
    RecordName::parse(of).expect("a record name")
}

fn kind() -> fs_kernel_interfaces::object::KindName {
    fs_kernel_interfaces::object::KindName::parse("Workflow").expect("a kind")
}

#[test]
fn a_shipped_record_comes_back_equal_from_the_host_fields() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let files = shipped_from_dir(Path::new(WORKFLOWS), None).expect("reads");
    assert_eq!(files.layers.len(), SHIPPED.len());
    for layer in &files.layers {
        let record = block_on(WorkflowShelf::over(&shelf).get(layer.workflow.name()))
            .expect("reads")
            .expect("kept");
        assert_eq!(record.parent, *layer, "{}", layer.workflow.name());
    }
}

#[test]
fn the_layers_are_the_fields_of_the_kind_sheet() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let layered = block_on(shelf.get(&kind(), &host_name(FOUR[0])))
        .expect("reads")
        .expect("kept");
    let shipped = layered.layer(Layer::Shipped);
    for field in ["title", "aliases", "steps"] {
        assert!(shipped.contains_key(field), "{field}");
    }
    assert!(layered.is_as_shipped(), "nothing own after an install");
    assert!(
        !shipped["steps"].is_empty(),
        "steps are an owned list, one value per step"
    );
}

#[test]
fn an_own_steps_list_round_trips_and_wins_as_a_whole() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let have = block_on(WorkflowShelf::over(&shelf).get(&name(FOUR[0])))
        .unwrap()
        .unwrap();
    let kept: Vec<_> = have
        .parent
        .workflow
        .steps()
        .iter()
        .take(1)
        .cloned()
        .collect();
    assert_ne!(kept, [] as [fs_workflow::Step; 0]);
    let own = OwnLayer {
        steps: Some(kept.clone()),
        ..OwnLayer::empty()
    };
    let store = LinkStore::over_link(&shelf, who(Actor::Person));
    block_on(OwnLayerWriter::over(&store).set(&name(FOUR[0]), own.clone())).expect("writes");
    let again = block_on(WorkflowShelf::over(&shelf).get(&name(FOUR[0])))
        .unwrap()
        .unwrap();
    assert_eq!(again.own, own);
    assert_eq!(again.resolve().steps().len(), 1);
    let layered = block_on(shelf.get(&kind(), &host_name(FOUR[0])))
        .unwrap()
        .unwrap();
    assert_eq!(layered.resolve()["steps"].source(), Source::Own);
    assert_eq!(layered.resolve()["title"].source(), Source::Inherited);
}

#[test]
fn an_own_empty_list_is_the_persons_empty_list_not_inherit() {
    let shelf = FakeShelf::default();
    installed(&shelf);
    let own = OwnLayer {
        steps: Some(Vec::new()),
        ..OwnLayer::empty()
    };
    let store = LinkStore::over_link(&shelf, who(Actor::Person));
    block_on(OwnLayerWriter::over(&store).set(&name(FOUR[0]), own)).expect("writes");
    let again = block_on(WorkflowShelf::over(&shelf).get(&name(FOUR[0])))
        .unwrap()
        .unwrap();
    assert_eq!(again.own.steps, Some(Vec::new()));
    assert_eq!(again.resolve().steps(), [] as [fs_workflow::Step; 0]);
}

#[test]
fn an_unreadable_stored_value_is_a_refusal_not_a_guess() {
    let shelf = FakeShelf::default();
    let mut fields = fs_record_words::Fields::new();
    fields.insert("title".into(), vec!["not json".into()]);
    block_on(shelf.put_shipped(&kind(), &host_name("broken"), fields)).expect("kept");
    assert!(block_on(WorkflowShelf::over(&shelf).get(&name("broken"))).is_err());
}

#[test]
fn an_own_layer_without_shipped_parent_has_no_workflow_to_run() {
    let shelf = FakeShelf::default();
    let mut fields = fs_record_words::Fields::new();
    fields.insert("aliases".into(), vec!["x".into()]);
    block_on(shelf.put_own(&kind(), &host_name("orphan"), fields)).expect("kept");
    assert!(
        block_on(WorkflowShelf::over(&shelf).get(&name("orphan")))
            .unwrap()
            .is_none()
    );
}

#[test]
fn an_orphan_is_listed_and_can_be_let_go_never_lost_silently() {
    let shelf = FakeShelf::default();
    let mut own = fs_record_words::Fields::new();
    own.insert("aliases".into(), vec!["x".into()]);
    block_on(shelf.put_own(&kind(), &host_name("orphan"), own)).expect("kept");
    let shelf_ref = WorkflowShelf::over(&shelf);
    assert_eq!(
        block_on(shelf_ref.orphans()).unwrap(),
        vec![name("orphan")],
        "listed although `get` has nothing to run"
    );
    block_on(shelf_ref.discard_orphan(&name("orphan"))).expect("let go");
    assert_eq!(
        block_on(shelf_ref.orphans()).unwrap(),
        Vec::<WorkflowName>::new()
    );
    assert!(
        block_on(shelf_ref.discard_orphan(&name("orphan"))).is_err(),
        "a record that is no orphan is not let go by this word"
    );
}
