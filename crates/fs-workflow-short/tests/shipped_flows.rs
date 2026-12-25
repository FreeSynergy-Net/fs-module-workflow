//! The nine shipped flows of the module are short TOML files (`workflows/*.toml`, profile `data`). Rows of the conversion (card WV-4):
//! for each flow, the plan read from the committed TOML equals the plan the Serverless Workflow importer reads from the YAML it was
//! converted from (kept below `tests/fixtures/serverless-workflow/` as foreign-standard sample input, byte for byte the last shipped
//! text): the same steps, the same binding (`kind = "Object"`, its `word`, no program, no variant), the same canonical digest. The file
//! carries the version the YAML said, its title is the one the YAML wrote (`workflow.title.<name>`, the name the short form derives it
//! from), and it is the writer's own output (writing the flow read from it gives the same bytes). The TOML plans run in `shipped_runs.rs`.

use std::fs;
use std::path::Path;

use fs_workflow::Shown;
use fs_workflow_import_swf::Walker;
use fs_workflow_run::{Plan, WorkflowDigest, shipped_from_dir};
use fs_workflow_short::flow::{Flow, Origin};
use fs_workflow_short::short_toml::read_flow;
use fs_workflow_short::short_write::{Profile, write_flow};

const SHIPPED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../workflows");
const FOREIGN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/serverless-workflow"
);

/// The nine flows and the word each is bound on.
const NINE: [(&str, &str); 9] = [
    ("object.archive.direct", "archive"),
    ("object.clone.direct", "clone"),
    ("object.create.direct", "create"),
    ("object.delete.confirmed", "delete"),
    ("object.link.direct", "link"),
    ("object.restore.direct", "restore"),
    ("object.unarchive.direct", "unarchive"),
    ("object.unlink.direct", "unlink"),
    ("object.update.direct", "update"),
];

fn shipped_text(name: &str) -> String {
    fs::read_to_string(Path::new(SHIPPED).join(format!("{name}.toml"))).expect("a shipped file")
}

fn toml_flow(name: &str) -> Flow {
    read_flow(&shipped_text(name), Origin::Other).unwrap_or_else(|why| panic!("{name}: {why}"))
}

fn from_toml(name: &str) -> Plan {
    toml_flow(name).plan
}

fn yaml_workflow(name: &str) -> fs_workflow::Workflow {
    let text =
        fs::read_to_string(Path::new(FOREIGN).join(format!("{name}.yaml"))).expect("a fixture");
    Walker.walk(&text, name).expect("a workflow").workflow
}

fn from_yaml(name: &str) -> Plan {
    Plan::read(&yaml_workflow(name)).unwrap_or_else(|why| panic!("{name}: {why:?}"))
}

/// The flow the YAML gives: its plan and the version the shipped reader takes from it.
fn yaml_flow(name: &str) -> Flow {
    let layers = shipped_from_dir(Path::new(FOREIGN), None)
        .expect("the fixtures")
        .layers;
    let layer = layers
        .into_iter()
        .find(|layer| layer.workflow.name().to_string() == name)
        .expect("a layer");
    Flow {
        plan: from_yaml(name),
        version: layer.version,
    }
}

#[test]
fn the_package_ships_exactly_the_nine_flows_as_toml_and_no_yaml() {
    let mut names: Vec<String> = fs::read_dir(SHIPPED)
        .expect("the folder")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let expected: Vec<String> = NINE
        .iter()
        .map(|(name, _)| format!("{name}.toml"))
        .collect();
    assert_eq!(names, expected);
}

#[test]
fn each_toml_plan_equals_the_plan_the_importer_reads_from_its_yaml() {
    for (name, _) in NINE {
        assert_eq!(from_toml(name), from_yaml(name), "{name}");
    }
}

#[test]
fn each_is_bound_on_object_with_its_word_and_no_program_or_variant() {
    for (name, word) in NINE {
        let toml = from_toml(name).binding;
        assert_eq!(toml, from_yaml(name).binding, "{name}");
        assert_eq!(toml.kind.as_deref(), Some("Object"), "{name}");
        assert_eq!(toml.word.as_deref(), Some(word), "{name}");
        assert_eq!(toml.program, None, "{name}");
        assert_eq!(toml.variant, None, "{name}");
    }
}

#[test]
fn each_has_the_same_canonical_digest_from_both_readers() {
    for (name, _) in NINE {
        let toml = WorkflowDigest::of(&from_toml(name)).expect("a digest");
        let yaml = WorkflowDigest::of(&from_yaml(name)).expect("a digest");
        assert_eq!(toml, yaml, "{name}");
    }
}

#[test]
fn each_carries_the_version_the_yaml_said() {
    for (name, _) in NINE {
        let version = toml_flow(name).version;
        assert!(version.is_some(), "{name}");
        assert_eq!(version, yaml_flow(name).version, "{name}");
    }
}

#[test]
fn each_yaml_title_is_the_name_the_short_form_derives_it_from() {
    for (name, _) in NINE {
        let derived = format!("workflow.title.{name}");
        let title = yaml_workflow(name).title;
        assert!(matches!(title, Shown::Imported(_)), "{name}");
        assert_eq!(title.text(), derived, "{name}");
    }
}

#[test]
fn each_file_is_the_writer_s_own_output_of_the_imported_flow() {
    for (name, _) in NINE {
        let text = shipped_text(name);
        let again = write_flow(&toml_flow(name), Profile::Data, &[]).expect("written");
        assert_eq!(again, text, "{name}: not byte-stable");
        let converted = write_flow(&yaml_flow(name), Profile::Data, &[]).expect("written");
        assert_eq!(converted, text, "{name}: not the converted text");
    }
}

#[test]
fn each_object_made_from_its_file_reads_back_as_the_plan_of_the_file() {
    for (name, _) in NINE {
        let flow = toml_flow(name);
        let workflow = flow.workflow().expect("a workflow");
        assert_eq!(Plan::read(&workflow).expect("a plan"), flow.plan, "{name}");
        assert_eq!(workflow.foreign_count(), 0, "{name}: no text is kept");
        assert_eq!(
            flow.shipped_layer().expect("a layer").version,
            flow.version,
            "{name}"
        );
    }
}
