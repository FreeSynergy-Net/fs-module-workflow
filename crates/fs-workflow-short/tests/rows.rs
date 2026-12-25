//! Kit rows of the short form reader (floors 2, 7 and the shape rules of CUT-workflow-short-form.md).

use fs_workflow_short::flow::Origin;
use fs_workflow_short::short_toml::read_flow;

const HEAD: &str = "[workflow]\nname = \"object-delete\"\nprofile = \"data\"\n";

fn refused(source: &str, word: &str) {
    let why = read_flow(source, Origin::Other)
        .expect_err("must be refused")
        .to_string();
    assert!(why.contains(word), "`{why}` does not name `{word}`");
}

#[test]
fn a_data_flow_reads_into_a_plan() {
    let source = format!("{HEAD}[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\n");
    assert!(read_flow(&source, Origin::Other).is_ok());
}

#[test]
fn f7_an_unknown_key_is_refused_with_its_name() {
    let source = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\nactr = \"person\"\n"
    );
    refused(&source, "actr");
}

#[test]
fn floor_2_a_data_file_carries_no_actor_and_no_gate() {
    for key in [
        "actor = \"person\"",
        "gate = \"confirm\"",
        "kind = \"objective\"",
        "actor-type = \"Person\"",
    ] {
        let source = format!(
            "{HEAD}[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\n{key}\n"
        );
        refused(&source, key.split(' ').next().unwrap());
    }
}

#[test]
fn a_process_file_may_describe_actor_and_gate() {
    let source = "[workflow]\nname = \"pipe-local\"\nprofile = \"process\"\n[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\nactor = \"machine\"\n";
    assert!(read_flow(source, Origin::Other).is_ok());
}

#[test]
fn an_unknown_profile_is_refused() {
    refused(
        "[workflow]\nname = \"x-y\"\nprofile = \"free\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\n",
        "free",
    );
}

#[test]
fn two_action_keys_and_none_are_refused() {
    let both =
        format!("{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\nswitch = []\n");
    refused(&both, "exactly one action key");
    let none = format!("{HEAD}[[step]]\nid = \"one\"\n");
    refused(&none, "exactly one action key");
}

#[test]
fn a_duplicate_id_and_an_unknown_then_are_refused() {
    let twice = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\n"
    );
    refused(&twice, "twice");
    let lost = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\nthen = \"nowhere\"\n"
    );
    refused(&lost, "nowhere");
}

#[test]
fn an_arm_without_when_is_refused() {
    let source = format!("{HEAD}[[step]]\nid = \"ask\"\nswitch = [{{ then = \"end\" }}]\n");
    refused(&source, "when");
}

#[test]
fn the_header_of_a_shipped_flow_names_version_for_and_word() {
    let source = "[workflow]\nname = \"object-delete\"\nprofile = \"data\"\nversion = \"0.0.1\"\nkind = \"Object\"\nword = \"delete\"\n[[step]]\nid = \"one\"\ncall = \"delete:0.0.1@fs\"\n";
    assert!(read_flow(source, Origin::Other).is_ok());
}

#[test]
fn a_title_in_the_header_is_refused_it_is_derived_from_the_name() {
    let source = "[workflow]\nname = \"object-delete\"\nprofile = \"data\"\ntitle = \"x\"\n[[step]]\nid = \"one\"\ncall = \"delete:0.0.1@fs\"\n";
    let why = read_flow(source, Origin::Other)
        .expect_err("refused")
        .to_string();
    assert!(why.contains("title"), "{why}");
}

#[test]
fn k2_a_with_value_holding_a_reference_is_refused() {
    let source = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\nwith = {{ x = \"${{ .input.repo }}\" }}\n"
    );
    refused(&source, "reference");
}

#[test]
fn c1_otherwise_on_a_call_step_is_refused() {
    let source =
        format!("{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\notherwise = \"end\"\n");
    refused(&source, "otherwise");
}

#[test]
fn c2_the_header_keys_and_actor_gate_must_be_texts() {
    let version = "[workflow]\nname = \"x-y\"\nprofile = \"data\"\nversion = 5\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\n";
    refused(version, "version");
    let actor = "[workflow]\nname = \"x-y\"\nprofile = \"process\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\nactor = 3\n";
    refused(actor, "actor");
}

#[test]
fn c3_a_file_over_the_limit_is_refused_before_it_is_parsed() {
    let big = "#".repeat(usize::try_from(fs_workflow_import_swf::FILE_LIMIT_BYTES).unwrap() + 1);
    refused(&big, "limit");
}

#[test]
fn an_object_of_a_call_to_an_unlisted_namespace_is_refused_with_the_namespace() {
    let source = format!("{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@nowhere\"\n");
    let flow = read_flow(&source, Origin::Other).expect("the file reads");
    let why = flow.workflow().expect_err("refused").to_string();
    assert!(why.contains("nowhere"), "{why}");
}
