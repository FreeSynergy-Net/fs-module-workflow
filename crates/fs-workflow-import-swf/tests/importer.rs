//! Pattern: Conformance suite – the importer on fixtures: the `Format` kit, and one red proof per rule (nothing dropped).

use std::path::Path;

use fs_kernel_formats::KindKey;
use fs_kernel_interfaces::module::{CommandFacts, Declaration};
use fs_kernel_interfaces::object::{CommandKey, Format, KindName, ReadLimits, run_format};
use fs_kernel_types::{BasicValue, CheckedName};
use fs_workflow_import_swf::{SwfCheck, SwfYaml, Walker, import_dir, register};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn fixture(name: &str) -> String {
    std::fs::read_to_string(Path::new(FIXTURES).join(name)).expect("a fixture")
}

fn declared() -> Declaration {
    let kind = KindKey::parse("workflows").expect("kind key");
    let name = KindName::parse("Workflow").expect("kind name");
    let key = |word: &str| CommandKey::of(&kind, word).expect("command key");
    Declaration::of(vec![
        CommandFacts::new(key("create"), name.clone(), "Create").for_import(),
        CommandFacts::new(key("step.add"), name, "Add").for_import(),
    ])
    .expect("a declaration")
}

#[test]
fn the_format_keeps_every_rule_of_the_kit_and_registers() {
    let format = SwfYaml::new();
    let report = run_format(
        &format,
        fixture("wip-continue.yaml").as_bytes(),
        b"\x00\x01 no flow\n",
        &declared(),
    );
    assert!(report.failures().is_empty(), "{:?}", report.failures());
    let mut registry = fs_kernel_interfaces::object::Registry::new();
    register(&mut registry).expect("registered");
    assert!(registry.get(format.spec().media_type.as_str()).is_some());
}

/// Red proof 1: the `run` input (our files write it as `run.input` beside `run.workflow`; swf-core alone drops it) is kept and the drop is named.
#[test]
fn run_input_is_kept_and_the_drop_is_named() {
    let walked = Walker
        .walk(&fixture("ff-and-tag.yaml"), "ff-and-tag.yaml")
        .expect("walks");
    let step = walked
        .workflow
        .steps()
        .iter()
        .find(|s| s.id().as_str() == "release-environment-check")
        .expect("the step");
    let raw = step.foreign[0].source().canonical();
    assert!(
        raw.contains("workflow:") && raw.contains("input:") && raw.contains("strict: true"),
        "{raw}"
    );
    assert!(
        walked
            .report
            .left_out
            .iter()
            .any(|l| l.contains("release-environment-check/run/input")),
        "{:?}",
        walked.report.left_out
    );
    // The check itself, on the bare task: swf-core really drops the key.
    let task = serde_json::json!({"run": {"workflow": {"namespace": "n", "name": "w", "version": "1"}, "input": {"a": 1}}});
    assert_eq!(SwfCheck::task(&task).dropped, ["/run/input"]);
}

/// Red proof 2: an unknown task kind is a foreign part with a reason, never dropped.
#[test]
fn an_unknown_task_kind_becomes_a_foreign_part() {
    let text = "document:\n  dsl: 1.0.3\n  namespace: n\n  name: odd\n  version: 0.0.1\ndo:\n  - mystery:\n      frobnicate: 1\n";
    let walked = Walker.walk(text, "odd.yaml").expect("walks");
    let step = &walked.workflow.steps()[0];
    assert!(step.kind_word.is_none());
    assert_eq!(step.foreign.len(), 1);
    assert_eq!(step.foreign[0].reason().as_str(), "off-spec");
    assert!(step.foreign[0].source().canonical().contains("frobnicate"));
}

/// Red proof 3: an expression stays as text, unchanged and not evaluated.
#[test]
fn an_expression_stays_text() {
    let text = "document:\n  dsl: 1.0.3\n  namespace: n\n  name: expr\n  version: 0.0.1\ndo:\n  - a:\n      set:\n        x: ${ .input.a + 1 }\n";
    let walked = Walker.walk(text, "expr.yaml").expect("walks");
    let step = &walked.workflow.steps()[0];
    let part = step
        .foreign
        .iter()
        .find(|p| p.reason().as_str() == "expression")
        .expect("expression part");
    assert_eq!(part.source().canonical(), "${ .input.a + 1 }");
}

#[test]
fn off_spec_files_and_the_fixture_folder_are_reported() {
    let imported = import_dir(
        Path::new(FIXTURES),
        Some(&Path::new(FIXTURES).join("aliases.tsv")),
    )
    .expect("folder");
    let r = &imported.report;
    assert_eq!((r.files, r.imported, r.failed.len()), (7, 7, 0), "{r}");
    // address-change (`do` inside `for`) and docs-cleanup (`run.script` as a string) are off-spec by our own writing.
    assert_eq!(r.swf_failed, 2, "{r}");
    assert!(
        r.foreign_per_reason.get("off-spec").copied().unwrap_or(0) >= 2,
        "{r}"
    );
    assert_eq!((r.aliases, r.aliases_unmatched), (1, 1));
    assert!(
        r.steps_per_kind.contains_key("switch")
            && r.steps_per_kind.contains_key("listen")
            && r.steps_per_kind.contains_key("emit")
    );
    let big = imported
        .workflows
        .iter()
        .find(|w| w.name().as_str() == "program-new")
        .expect("program-new");
    assert!(big.steps().len() > 50);
    assert!(big.foreign.iter().any(|f| f.reason().as_str() == "comment"));
}

#[test]
fn the_reading_has_the_workflow_first_then_its_steps() {
    let format = SwfYaml::new();
    let kind = KindKey::parse("workflows").expect("kind");
    let bytes = fixture("wip-continue.yaml");
    let reading = format
        .read(
            &mut bytes.as_bytes(),
            &kind,
            ReadLimits::new(u64::MAX, usize::MAX),
        )
        .expect("reads");
    assert_eq!(reading.made[0].place, 0);
    assert!(
        reading.made[1..]
            .iter()
            .all(|m| m.onto == Some(0) && m.word == "step.add")
    );
}

/// The whole real folder, read-only: `FS_WORKFLOWS_DIR=/srv/FreeSynergy/fs-tool-release/workflows cargo test -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real flow folder named by FS_WORKFLOWS_DIR"]
fn the_real_folder_is_read() {
    let dir = std::env::var("FS_WORKFLOWS_DIR").expect("FS_WORKFLOWS_DIR");
    let tsv = Path::new(&dir).join("../data/workflow-aliases.tsv");
    let imported =
        import_dir(Path::new(&dir), tsv.exists().then_some(tsv.as_path())).expect("folder");
    println!("{}", imported.report);
    for f in &imported.report.per_file {
        println!(
            "FILE {} steps {} foreign {} left_out {}",
            f.file,
            f.steps,
            f.foreign,
            f.left_out.len()
        );
    }
    assert_eq!(
        imported.report.failed.len(),
        0,
        "{:?}",
        imported.report.failed
    );
}

/// `document.metadata` is typed once at the edge: scalars under checked keys are typed, anything else is counted untyped (and stays in
/// the foreign `document` part).
#[test]
fn the_document_metadata_is_typed_once() {
    use fs_workflow::MetadataValue;
    let text = "document:\n  dsl: 1.0.3\n  namespace: n\n  name: a.b\n  version: 0.0.1\n  title: t\n  metadata:\n    k:text: x\n    k:n: 7\n    k:f: true\n    k:list: [1, 2]\n    k:nil:\ndo:\n  - s:\n      call: c:0.0.1@fs\n";
    let workflow = Walker.walk(text, "a.b").expect("a workflow").workflow;
    let m = &workflow.metadata;
    assert_eq!(m.get("k:text"), Some(&MetadataValue::Text("x".into())));
    assert_eq!(m.get("k:n"), Some(&MetadataValue::Whole(7)));
    assert_eq!(m.get("k:f"), Some(&MetadataValue::Flag(true)));
    assert_eq!(m.get("k:list"), None);
    assert_eq!(m.untyped(), 2);
    assert_eq!(m.text("k:text"), Some("x"));
    assert_eq!(m.text("k:n"), None);
    // nothing is lost: the whole mapping is still in the foreign part
    assert!(
        workflow
            .foreign
            .iter()
            .any(|p| p.source().canonical().contains("k:list"))
    );
}

/// The step-level `freesynergy.net:kind` is the typed field `task_kind`; a word that is neither `objective` nor `subjective` has no place in
/// the model and is named, never guessed (the document-level key of the same name is another thing: the object kind).
#[test]
fn the_step_kind_is_a_typed_field_and_a_bad_word_is_named() {
    use fs_workflow::TaskKind;
    let flow = |word: &str| {
        format!(
            "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: kinds\n  version: 0.0.1\ndo:\n  - one:\n      call: act:1.0.0@rec\n      metadata:\n        freesynergy.net:kind: {word}\n"
        )
    };
    let good = Walker
        .walk(&flow("subjective"), "kinds.yaml")
        .expect("walks");
    assert_eq!(
        good.workflow.steps()[0].task_kind,
        Some(TaskKind::Subjective)
    );
    let other = Walker
        .walk(&flow("objective"), "kinds.yaml")
        .expect("walks");
    assert_eq!(
        other.workflow.steps()[0].task_kind,
        Some(TaskKind::Objective)
    );
    let bad = Walker.walk(&flow("neither"), "kinds.yaml").expect("walks");
    assert_eq!(bad.workflow.steps()[0].task_kind, None);
    assert!(
        bad.report
            .left_out
            .iter()
            .any(|line| line.contains("kind `neither`")),
        "{:?}",
        bad.report.left_out
    );
}
