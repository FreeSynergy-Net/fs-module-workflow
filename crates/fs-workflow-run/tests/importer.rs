//! The importer bodies over the layered store (profile shape, own wins) and who may start it (the shipped files of the module are read
//! in `fs-workflow-host/tests/shipped_files.rs`, where the install reads the short form).
//!
//! Pattern: Conformance run (the kit rows over the in-memory store) plus scenarios.

use fs_kernel_interfaces::module::{Actor, Caller, Context};
use fs_kernel_types::WorkflowName;
use fs_kernel_types::{BasicValue as _, CheckedName, PersonArt, PersonRef, Reference};
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::*;
use fs_workflow_run::kit::{InstallerSeat, MemoryStore};
use fs_workflow_run::{Imported, Importer, LayerStore, OwnLayer, OwnLayerWriter, StoreImporter};

/// The identity of the link, minted here in the test (the kit never mints one).
fn who(actor: Actor) -> Context {
    let caller = Caller::Connection(fs_kernel_way::Caller::made_up("1000", None));
    let person = PersonRef {
        id: Reference::parse("https://example.org/ada").expect("a reference"),
        art: PersonArt::Person,
        abzug: None,
    };
    Context::from_connection(caller, actor, person)
}

#[test]
fn rows_hold_for_a_person() {
    let store = MemoryStore::acting_as(who(Actor::Person));
    let importer = StoreImporter::over(&store);
    import_keeps_own_layer(&importer, &store);
    import_unchanged_is_unchanged(&importer, &store);
    import_empty_own_is_shipped(&importer, &store);
    import_keeps_foreign_and_body(&importer, &store);
}

#[test]
fn a_run_or_bot_cannot_import_or_write_an_own_layer() {
    let store = MemoryStore::acting_as(who(Actor::Bot));
    import_refuses_a_run(&StoreImporter::over(&store), &store);
}

#[test]
fn rows_hold_for_the_install_identity() {
    // The link under the installer carries a BOT identity on purpose: the role, not the link's actor, decides.
    let store = MemoryStore::acting_as(who(Actor::Bot)).under(InstallerSeat);
    writer_installer_refreshes_shipped_only(&store);
}

#[test]
fn rows_hold_for_a_person_as_writer() {
    writer_person_writes_own(&MemoryStore::acting_as(who(Actor::Person)));
}

#[test]
fn rows_hold_for_nobody_else() {
    writer_nobody_else_writes(&MemoryStore::acting_as(who(Actor::Bot)));
}

fn layer(title: &str, version: &str) -> fs_workflow_run::ShippedLayer {
    fs_workflow_run::ShippedLayer {
        workflow: fs_workflow::Workflow::new(
            WorkflowName::parse("install-sample").expect("a name"),
            fs_workflow::Shown::Imported(
                <fs_kernel_types::Text as fs_kernel_types::BasicValue>::parse(title).expect("text"),
            ),
        ),
        version: Some(fs_workflow_run::ShippedVersion::parse(version).expect("a version")),
    }
}

/// The install path under a PERSON identity (the K5 test, still true): it refreshes the shipped layer and leaves the own layer; the own layer writer stays
/// person-only, and the same import under a bot is refused whole (nothing changes).
#[test]
fn the_install_path_refreshes_shipped_and_only_a_person_writes_the_own_layer() {
    let name = WorkflowName::parse("install-sample").expect("a name");
    let person = MemoryStore::acting_as(who(Actor::Person));
    let install = StoreImporter::over(&person);
    block_on(install.import(&[layer("One", "1")])).expect("added");
    let own = OwnLayer {
        title: Some(fs_workflow::Shown::Imported(
            <fs_kernel_types::Text as fs_kernel_types::BasicValue>::parse("Mine").expect("text"),
        )),
        ..OwnLayer::empty()
    };
    block_on(OwnLayerWriter::over(&person).set(&name, own)).expect("a person");
    let said = block_on(install.import(&[layer("Two", "2")])).expect("refreshed");
    assert_eq!(said, [Imported::Refreshed(name.clone())]);
    let have = block_on(person.record(&name))
        .expect("read")
        .expect("there");
    assert_eq!(
        have.parent.workflow.title.text(),
        "Two",
        "shipped refreshed"
    );
    assert_eq!(
        have.own.title.as_ref().map(|t| t.text().clone()),
        Some("Mine".to_owned()),
        "own kept"
    );
    assert_eq!(have.resolve().title.text(), "Mine");

    let bot = MemoryStore::acting_as(who(Actor::Bot));
    assert!(block_on(OwnLayerWriter::over(&bot).set(&name, OwnLayer::empty())).is_err());
    assert!(block_on(StoreImporter::over(&bot).import(&[layer("One", "1")])).is_err());
    assert!(
        block_on(bot.record(&name)).expect("read").is_none(),
        "nothing was kept"
    );
}

/// The install-path twin of the K5 test: under the INSTALL identity (no person) the same import adds, then refreshes the shipped
/// layer of a record a person has edited, and the own layer stays; the install identity cannot write the own layer, and an import
/// under a bot without the install role is refused whole.
#[test]
fn the_install_identity_refreshes_shipped_and_never_writes_the_own_layer() {
    let name = WorkflowName::parse("install-sample").expect("a name");
    let install = MemoryStore::acting_as(who(Actor::Bot)).under(InstallerSeat);
    let importer = StoreImporter::over(&install);
    block_on(importer.import(&[layer("One", "1")])).expect("added");
    let mut kept = block_on(install.record(&name))
        .expect("read")
        .expect("there");
    kept.own = OwnLayer {
        title: Some(fs_workflow::Shown::Imported(
            <fs_kernel_types::Text as fs_kernel_types::BasicValue>::parse("Mine").expect("text"),
        )),
        ..OwnLayer::empty()
    };
    block_on(install.keep(&name, kept)).expect("a person's edit, as the host kept it");
    let said = block_on(importer.import(&[layer("Two", "2")])).expect("refreshed");
    assert_eq!(said, [Imported::Refreshed(name.clone())]);
    let have = block_on(install.record(&name))
        .expect("read")
        .expect("there");
    assert_eq!(
        have.parent.workflow.title.text(),
        "Two",
        "shipped refreshed"
    );
    assert_eq!(have.resolve().title.text(), "Mine", "own kept");
    assert!(block_on(OwnLayerWriter::over(&install).set(&name, OwnLayer::empty())).is_err());
    assert!(block_on(OwnLayerWriter::over(&install).clear(&name)).is_err());

    // Without the role the same bot link is refused whole.
    let bot = MemoryStore::acting_as(who(Actor::Bot));
    assert!(block_on(StoreImporter::over(&bot).import(&[layer("One", "1")])).is_err());
}
