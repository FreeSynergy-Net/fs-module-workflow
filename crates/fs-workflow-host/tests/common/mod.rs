//! Shared helpers of the slice tests (fakes, identities, the package folder).
#![allow(dead_code, unused_imports)]

pub use std::fs;
pub use std::path::{Path, PathBuf};

pub use fs_kernel_interfaces::module::{Actor, Caller, Context};
pub use fs_kernel_interfaces::object::{Budget, STEPS};
pub use fs_kernel_types::WorkflowName;
pub use fs_kernel_types::{BasicValue as _, CheckedName, PersonArt, PersonRef, Reference, Text};
pub use fs_workflow::Shown;
pub use fs_workflow_host::fake::{FakeDoor, FakeShelf, host_declaration};
pub use fs_workflow_host::{
    HostRunner, LinkStore, PackageSource, ShelfSource, Subject, WorkflowShelf, install_package,
};
pub use fs_workflow_run::kit::exec::block_on;
pub use fs_workflow_run::kit::fake::AskTarget;
pub use fs_workflow_run::{
    Answer, CallTarget, CallTargets, CommandTarget, Imported, Importer, OperatorTarget, OwnLayer,
    OwnLayerWriter, RecordRef, RunOutcome, Sort, StoreImporter, TaskRegistry, WorkflowSource,
    namespaces,
};

/// The package's own folder of shipped flows (the short TOML form).
pub const WORKFLOWS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../workflows");
/// The same nine flows in the Serverless Workflow form they were converted from (foreign-standard fixtures).
pub const FOREIGN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fs-workflow-short/tests/fixtures/serverless-workflow"
);
/// Every workflow the package ships (the four of life and the five of the second wave), sorted.
pub const SHIPPED: [&str; 9] = [
    "object.archive.direct",
    "object.clone.direct",
    "object.create.direct",
    "object.delete.confirmed",
    "object.link.direct",
    "object.restore.direct",
    "object.unarchive.direct",
    "object.unlink.direct",
    "object.update.direct",
];
pub const FOUR: [&str; 4] = [
    "object.create.direct",
    "object.delete.confirmed",
    "object.restore.direct",
    "object.update.direct",
];

pub fn who(actor: Actor) -> Context {
    let caller = Caller::Connection(fs_kernel_way::Caller::made_up("1000", None));
    let person = PersonRef {
        id: Reference::parse("https://example.org/ada").expect("a reference"),
        art: PersonArt::Person,
        abzug: None,
    };
    Context::from_connection(caller, actor, person)
}

pub fn name(text: &str) -> WorkflowName {
    WorkflowName::parse(text).expect("a name")
}

/// The own programs of the module's package, as the package host hands them in from the checked package.
pub fn own_programs() -> Vec<fs_kernel_interfaces::module::ProgramName> {
    vec![fs_kernel_interfaces::module::ProgramName::parse("workflow").expect("a program")]
}

pub fn package() -> PackageSource {
    PackageSource::installed_at(WORKFLOWS, own_programs())
}

pub fn installed(shelf: &FakeShelf) {
    // The host's own seat of the install hook is no person: the role decides, not the label.
    let done =
        block_on(install_package(shelf, who(Actor::Bot), &package(), None)).expect("installs");
    assert_eq!(done.imported.len(), SHIPPED.len());
}

pub fn own_title(text: &str) -> OwnLayer {
    OwnLayer {
        title: Some(Shown::Imported(Text::parse(text).expect("a title"))),
        ..OwnLayer::empty()
    }
}

pub fn title_of(shelf: &FakeShelf, of: &str) -> String {
    let source = ShelfSource::over(shelf);
    let workflow = block_on(source.workflow(&name(of)))
        .expect("reads")
        .expect("there is one");
    format!("{:?}", workflow.title)
}

pub fn targets() -> CallTargets {
    let mut targets = CallTargets::new();
    for namespace in namespaces() {
        let target: Box<dyn CallTarget> = match namespace.sort {
            Sort::Command => Box::new(
                CommandTarget::new(namespace.key, host_declaration()).for_subject("workflow"),
            ),
            Sort::Operator => Box::new(OperatorTarget::new(
                namespace.key,
                Box::new(AskTarget(Answer::Yes)),
            )),
        };
        targets.register(target).expect("distinct");
    }
    targets
}

pub fn start(
    shelf: &FakeShelf,
    door: &FakeDoor,
    of: &str,
    subject: Subject,
) -> fs_workflow_run::RunReport {
    let (tasks, targets) = (TaskRegistry::standard(), targets());
    let runner = HostRunner::new(shelf, &tasks, &targets, Budget::of([(STEPS, 10)]));
    block_on(runner.start(door, &name(of), subject))
}

/// A copy of the package with the title of one file changed: the next release of the same package.
pub fn changed_package() -> PackageSource {
    // one folder per call and per process: two tests that build it at once (nextest runs each test in its own process) never share one
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("slice-package-v2-{}-{call}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a folder");
    for of in FOUR {
        let text =
            fs::read_to_string(Path::new(WORKFLOWS).join(format!("{of}.toml"))).expect("a file");
        let text = if of == FOUR[0] {
            text.replace("version = \"0.0.1\"", "version = \"0.0.2\"")
        } else {
            text
        };
        fs::write(dir.join(format!("{of}.toml")), text).expect("written");
    }
    PackageSource::installed_at(dir, own_programs())
}

/// The shipped layers of the package's own files, in name order (each short TOML file read into its objects).
pub fn shipped_layers() -> Vec<fs_workflow_run::ShippedLayer> {
    SHIPPED
        .iter()
        .map(|of| {
            let text = fs::read_to_string(Path::new(WORKFLOWS).join(format!("{of}.toml")))
                .expect("a file");
            fs_workflow_short::short_toml::read_flow(&text, fs_workflow_short::flow::Origin::Other)
                .and_then(|flow| flow.shipped_layer())
                .expect("a shipped layer")
        })
        .collect()
}
