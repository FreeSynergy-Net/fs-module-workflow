//! The version of a file is a header fact beside the plan: it round-trips byte for byte, a bad one is refused, and it never changes
//! the plan or its digest.

use fs_kernel_types::CheckedName;
use fs_workflow_run::WorkflowDigest;
use fs_workflow_short::flow::Origin;
use fs_workflow_short::short_toml::read_flow;
use fs_workflow_short::short_write::{Profile, write_flow};

const VERSIONED: &str = "[workflow]\nname = \"object-delete\"\nprofile = \"data\"\nversion = \"0.0.1\"\nkind = \"Object\"\nword = \"delete\"\n\n[[step]]\nid = \"one\"\ncall = \"delete:0.0.1@fs\"\n";

#[test]
fn the_version_comes_into_the_flow_and_goes_back_out_after_profile() {
    let flow = read_flow(VERSIONED, Origin::Other).expect("a flow");
    assert_eq!(
        flow.version.as_ref().map(CheckedName::as_str),
        Some("0.0.1")
    );
    assert_eq!(
        write_flow(&flow, Profile::Data, &[]).expect("written"),
        VERSIONED
    );
}

#[test]
fn the_version_is_not_part_of_the_plan() {
    let other = VERSIONED.replace("0.0.1\"\nkind", "0.0.2\"\nkind");
    let (one, two) = (
        read_flow(VERSIONED, Origin::Other).expect("a flow"),
        read_flow(&other, Origin::Other).expect("a flow"),
    );
    assert_ne!(one.version, two.version);
    assert_eq!(one.plan, two.plan);
    assert_eq!(
        WorkflowDigest::of(&one.plan).expect("a digest"),
        WorkflowDigest::of(&two.plan).expect("a digest")
    );
}

#[test]
fn a_version_with_a_space_is_refused() {
    let source = VERSIONED.replace("\"0.0.1\"", "\"0.0 1\"");
    let why = read_flow(&source, Origin::Other)
        .expect_err("refused")
        .to_string();
    assert!(why.contains("version"), "{why}");
}
