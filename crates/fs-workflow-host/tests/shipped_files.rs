//! The package's own files: the nine shipped flows are short TOML files, the install reads them into objects, and the installed record of
//! each equals the record the importer makes from the Serverless Workflow text it was converted from (card WV-5). The YAML record also
//! keeps its source text whole in `foreign` (the document part, the raw task of each step, its expressions); the short form keeps no text
//! (its parts are typed fields), so the rows compare every field but `foreign` and say so.

mod common;

use common::*;
use fs_workflow::{Step, Workflow};
use fs_workflow_run::kit::MemoryStore;
use fs_workflow_run::{ActionBinding, OwnLayerWriter, Plan, ResolvedSource, WorkflowDigest};

fn record(shelf: &FakeShelf, of: &str) -> fs_workflow_run::WorkflowRecord {
    block_on(WorkflowShelf::over(shelf).get(&name(of)))
        .expect("reads")
        .expect("kept")
}

fn installed_from(dir: &str) -> FakeShelf {
    let shelf = FakeShelf::default();
    let done = block_on(install_package(
        &shelf,
        who(Actor::Bot),
        &PackageSource::installed_at(dir, own_programs()),
        None,
    ))
    .expect("installs");
    assert_eq!(done.imported.len(), SHIPPED.len(), "{:?}", done.report);
    shelf
}

/// The step without its source text.
fn typed(step: &Step) -> Step {
    let mut step = step.clone();
    step.foreign.clear();
    step
}

/// The workflow without its source text, field by field.
fn assert_same_but_foreign(yaml: &Workflow, toml: &Workflow, of: &str) {
    assert_eq!(yaml.name(), toml.name(), "{of}");
    assert_eq!(yaml.title, toml.title, "{of}");
    assert_eq!(yaml.summary, toml.summary, "{of}");
    assert_eq!(yaml.aliases, toml.aliases, "{of}");
    assert_eq!(yaml.metadata, toml.metadata, "{of}");
    assert_eq!(yaml.body(), toml.body(), "{of}");
    let yaml_steps: Vec<Step> = yaml.steps().iter().map(typed).collect();
    let toml_steps: Vec<Step> = toml.steps().iter().map(typed).collect();
    assert_eq!(yaml_steps, toml_steps, "{of}");
    assert_eq!(
        toml.foreign_count(),
        0,
        "{of}: the short form keeps no text"
    );
}

#[test]
fn the_install_reads_the_nine_short_files_and_no_other_file() {
    let shelf = FakeShelf::default();
    let done =
        block_on(install_package(&shelf, who(Actor::Bot), &package(), None)).expect("installs");
    assert_eq!(done.imported.len(), SHIPPED.len());
    assert!(done.report.failed.is_empty(), "{:?}", done.report.failed);
    let files: Vec<&str> = done
        .report
        .per_file
        .iter()
        .map(|f| f.file.as_str())
        .collect();
    let expected: Vec<String> = SHIPPED.iter().map(|of| format!("{of}.toml")).collect();
    assert_eq!(files, expected);
}

#[test]
fn each_installed_record_from_toml_equals_the_one_from_its_yaml() {
    let (from_yaml, from_toml) = (installed_from(FOREIGN), installed_from(WORKFLOWS));
    for of in SHIPPED {
        let (yaml, toml) = (record(&from_yaml, of), record(&from_toml, of));
        assert_same_but_foreign(&yaml.parent.workflow, &toml.parent.workflow, of);
        assert_eq!(yaml.parent.version, toml.parent.version, "{of}");
        assert!(toml.parent.version.is_some(), "{of}");
        assert_eq!(yaml.own, toml.own, "{of}");
    }
}

#[test]
fn each_installed_record_from_toml_has_the_digest_of_the_one_from_its_yaml() {
    let (from_yaml, from_toml) = (installed_from(FOREIGN), installed_from(WORKFLOWS));
    for of in SHIPPED {
        let digest = |shelf: &FakeShelf| {
            let plan = Plan::read(&record(shelf, of).parent.workflow).expect("a plan");
            WorkflowDigest::of(&plan).expect("a digest")
        };
        assert_eq!(digest(&from_yaml), digest(&from_toml), "{of}");
    }
}

#[test]
fn a_name_brought_by_a_toml_and_a_yaml_file_is_refused_for_both() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("package-both-forms-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a folder");
    let of = FOUR[0];
    for (from, extension) in [(WORKFLOWS, "toml"), (FOREIGN, "yaml")] {
        fs::copy(
            Path::new(from).join(format!("{of}.{extension}")),
            dir.join(format!("{of}.{extension}")),
        )
        .expect("copied");
    }
    fs::copy(
        Path::new(WORKFLOWS).join(format!("{}.toml", FOUR[1])),
        dir.join(format!("{}.toml", FOUR[1])),
    )
    .expect("copied");
    let shelf = FakeShelf::default();
    let done = block_on(install_package(
        &shelf,
        who(Actor::Bot),
        &PackageSource::installed_at(&dir, own_programs()),
        None,
    ))
    .expect("installs");
    assert_eq!(done.imported.len(), 1, "only the other flow stays");
    assert_eq!(done.report.failed.len(), 2, "{:?}", done.report.failed);
    for (_, why) in &done.report.failed {
        assert!(
            why.contains(&format!("{of}.toml")) && why.contains(&format!("{of}.yaml")),
            "{why}"
        );
    }
    assert!(
        block_on(WorkflowShelf::over(&shelf).get(&name(of)))
            .expect("reads")
            .is_none()
    );
}

/// A package folder holding one shipped flow whose header names `program` with `for`, in the short form or in the YAML form.
fn package_with_for(label: &str, program: &str, yaml: bool) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("package-for-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a folder");
    let of = FOUR[0];
    if yaml {
        let text =
            fs::read_to_string(Path::new(FOREIGN).join(format!("{of}.yaml"))).expect("a file");
        let text = text.replace(
            "    freesynergy.net:kind: Object",
            &format!("    freesynergy.net:for: {program}\n    freesynergy.net:kind: Object"),
        );
        fs::write(dir.join(format!("{of}.yaml")), text).expect("written");
    } else {
        let text =
            fs::read_to_string(Path::new(WORKFLOWS).join(format!("{of}.toml"))).expect("a file");
        let text = text.replace(
            "kind = \"Object\"",
            &format!("for = \"{program}\"\nkind = \"Object\""),
        );
        fs::write(dir.join(format!("{of}.toml")), text).expect("written");
    }
    dir
}

fn install_with(
    dir: &Path,
    programs: Vec<fs_kernel_interfaces::module::ProgramName>,
) -> (FakeShelf, fs_workflow_host::Installed) {
    let shelf = FakeShelf::default();
    let done = block_on(install_package(
        &shelf,
        who(Actor::Bot),
        &PackageSource::installed_at(dir, programs),
        None,
    ))
    .expect("installs");
    (shelf, done)
}

#[test]
fn a_for_naming_the_package_s_own_program_is_kept_on_the_install() {
    for yaml in [false, true] {
        let dir = package_with_for(&format!("own-{yaml}"), "workflow", yaml);
        let (shelf, done) = install_with(&dir, own_programs());
        assert_eq!(done.imported.len(), 1, "{:?}", done.report.failed);
        let kept = record(&shelf, FOUR[0]);
        assert_eq!(
            kept.parent.workflow.metadata.text("freesynergy.net:for"),
            Some("workflow")
        );
    }
}

#[test]
fn a_for_naming_another_program_is_refused_and_the_file_named() {
    for (yaml, file) in [(false, "toml"), (true, "yaml")] {
        let dir = package_with_for(&format!("other-{yaml}"), "files", yaml);
        let (shelf, done) = install_with(&dir, own_programs());
        assert_eq!(done.imported.len(), 0);
        let expected = format!("{}.{file}", FOUR[0]);
        assert!(
            done.report
                .failed
                .iter()
                .any(|(name, why)| *name == expected && why.contains("`files`")),
            "{:?}",
            done.report.failed
        );
        assert!(
            block_on(WorkflowShelf::over(&shelf).get(&name(FOUR[0])))
                .expect("reads")
                .is_none()
        );
    }
}

#[test]
fn a_package_with_no_program_refuses_every_for_and_installs_its_other_files() {
    let dir = package_with_for("none", "workflow", false);
    fs::copy(
        Path::new(WORKFLOWS).join(format!("{}.toml", FOUR[1])),
        dir.join(format!("{}.toml", FOUR[1])),
    )
    .expect("copied");
    let (_, done) = install_with(&dir, Vec::new());
    assert_eq!(done.imported.len(), 1, "the flow without `for` stays");
    assert_eq!(done.report.failed.len(), 1, "{:?}", done.report.failed);
}

#[test]
fn the_files_of_the_module_import_as_shipped_layers() {
    let layers = shipped_layers();
    assert_eq!(layers.len(), 9);
    assert!(layers.iter().all(|l| l.version.is_some()));
    assert!(
        layers
            .iter()
            .all(|l| ActionBinding::read(&l.workflow).is_some())
    );
    let store = MemoryStore::acting_as(who(Actor::Person));
    let importer = StoreImporter::over(&store);
    let first = block_on(importer.import(&layers)).expect("imported");
    assert!(first.iter().all(|i| matches!(i, Imported::Added(_))));
    let again = block_on(importer.import(&layers)).expect("imported");
    assert!(again.iter().all(|i| matches!(i, Imported::Unchanged(_))));
}

#[test]
fn the_runner_reads_the_resolved_workflow() {
    let store = MemoryStore::acting_as(who(Actor::Person));
    block_on(StoreImporter::over(&store).import(&shipped_layers())).expect("imported");
    let of = name("object.create.direct");
    block_on(OwnLayerWriter::over(&store).set(&of, own_title("Mine"))).expect("a person");
    let source = ResolvedSource::over(&store);
    let read = block_on(source.workflow(&of))
        .expect("read")
        .expect("there");
    assert_eq!(read.title.text(), "Mine");
    let unknown = name("ghost");
    assert!(
        block_on(fs_workflow_run::LayerStore::record(&store, &unknown))
            .expect("read")
            .is_none()
    );
    assert!(block_on(OwnLayerWriter::over(&store).clear(&unknown)).is_err());
}
