//! Round-trip rows of the short form: TOML -> plan -> TOML -> plan is the same plan, and the writer's text is canonical (writing the
//! plan that was read from the writer's own text gives the same bytes). The YAML side of the equality (Serverless Workflow YAML ->
//! workflow -> plan) is the row of the conversion head, which runs both readers on the 17 shipped files before the YAML is deleted.

use fs_workflow_short::short_toml::read_flow;
use fs_workflow_short::short_write::write_flow;

const DELETE: &str = r#"[workflow]
name = "object-delete"
profile = "data"

[[step]]
id = "confirm"
call = "confirm:0.0.1@operator"

[step.with]
text = "workflow.confirm.delete"

[[step]]
id = "route"
otherwise = "end"

[[step.switch]]
when = { test = "answer", step = "confirm", equals = "yes" }
then = "delete"

[[step.switch]]
when = { test = "answer", step = "confirm", equals = "no" }
then = "end"

[[step]]
id = "delete"
call = "delete:0.0.1@fs"
"#;

const FIELD: &str = r#"[workflow]
name = "count-rounds"
profile = "process"

[[step]]
id = "check"
call = "gates:0.0.18@fs"
then = "again"

[[step]]
id = "again"
otherwise = "end"

[[step.switch]]
when = { test = "field", step = "check", field = "round", equals = 3 }
then = "check"
"#;

fn round(source: &str, profile: &str) {
    let plan = read_flow(source).expect("the source reads");
    let text = write_flow(&plan, profile, &[]).expect("the plan writes");
    let again = read_flow(&text).expect("the written text reads");
    assert_eq!(plan, again, "the plan changed in the round trip:\n{text}");
    let text2 = write_flow(&again, profile, &[]).expect("writes again");
    assert_eq!(text, text2, "the text is not canonical");
}

#[test]
fn a_confirm_flow_with_arms_and_otherwise_round_trips() {
    round(DELETE, "data");
}

#[test]
fn a_field_test_and_a_then_round_trip() {
    round(FIELD, "process");
}

#[test]
fn the_canonical_text_is_the_text_of_the_rows() {
    let plan = read_flow(DELETE).unwrap();
    assert_eq!(write_flow(&plan, "data", &[]).unwrap(), DELETE);
    let plan = read_flow(FIELD).unwrap();
    assert_eq!(write_flow(&plan, "process", &[]).unwrap(), FIELD);
}

#[test]
fn comments_are_kept_as_lines_before_the_header() {
    let plan = read_flow(DELETE).unwrap();
    let text = write_flow(&plan, "data", &["why: a rule lives here", "second line"]).unwrap();
    assert!(text.starts_with("# why: a rule lives here\n# second line\n[workflow]"));
    assert_eq!(
        read_flow(&text).unwrap(),
        plan,
        "comments change nothing in the plan"
    );
}

#[test]
fn a_reference_in_with_is_refused_with_a_sentence_until_the_reader_has_a_key_for_it() {
    use fs_kernel_types::CheckedName as _;
    use fs_workflow::{CallRef, StepId};
    use fs_workflow_run::{Arg, InputRef, Plan, TaskStep};
    let id = StepId::parse("one").unwrap();
    let call = CallRef::parse("a.b:0.0.1@operator").unwrap();
    let with = vec![Arg::input(
        "repo",
        InputRef::parse("${ .input.repo }").unwrap(),
    )];
    let name = fs_kernel_types::WorkflowName::parse("pipe-local").unwrap();
    let plan = Plan::new(name, vec![TaskStep::call_with(id, call, with)]);
    let why = write_flow(&plan, "data", &[])
        .expect_err("refused")
        .to_string();
    assert!(why.contains("reference") && why.contains("repo"), "{why}");
}
