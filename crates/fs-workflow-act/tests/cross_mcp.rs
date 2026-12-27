//! The cross row of the generic start: the arguments of an MCP call -> `read_workflow_start` (the MCP reader) -> the command bytes ->
//! `read_act` -> `ActStart`. The two ends agree on the one spelling (`input-<name>`, `subject`) or the row is red.

use fs_core_command::{ParamName, encode};
use fs_core_format_mcp::read_workflow_start;
use fs_workflow_act::{ActRefusal, DeclaredInput, INPUT_PREFIX, SUBJECT, read_act, workflow_of};

const SUBJECT_ID: &str = "0193a5c0-7d3e-7000-8000-000000000001";

fn declared() -> Vec<DeclaredInput> {
    vec![
        DeclaredInput::required(ParamName::parse("title").expect("a name")),
        DeclaredInput::optional(ParamName::parse("subject").expect("a name")),
    ]
}

fn bytes_of(arguments: &str) -> Vec<u8> {
    encode(&read_workflow_start(arguments).expect("the MCP reader reads it")).expect("bytes")
}

#[test]
fn the_two_ends_use_the_same_two_words() {
    assert_eq!(fs_core_format_mcp::INPUT_PREFIX, INPUT_PREFIX);
    assert_eq!(SUBJECT, "subject");
}

#[test]
fn an_mcp_start_reads_into_the_start_of_the_run() {
    let wire = bytes_of(&format!(
        r#"{{"workflow":"new-task","subject":"{SUBJECT_ID}","inputs":{{"title":"Buy milk"}}}}"#
    ));
    assert_eq!(workflow_of(&wire).expect("a workflow").as_str(), "new-task");
    let start = read_act(&wire, &declared()).expect("reads");
    assert_eq!(start.subject.expect("a subject").to_string(), SUBJECT_ID);
    assert_eq!(
        start.inputs,
        [(ParamName::parse("title").unwrap(), "Buy milk".to_owned())]
    );
}

#[test]
fn an_input_called_subject_never_meets_the_subject_and_an_undeclared_input_is_refused() {
    let sneaky = bytes_of(r#"{"workflow":"new-task","inputs":{"title":"x","subject":"y"}}"#);
    assert_eq!(
        read_act(&sneaky, &declared()),
        Err(ActRefusal::UndeclaredInput)
    );
    let extra = bytes_of(r#"{"workflow":"new-task","inputs":{"title":"x","color":"red"}}"#);
    assert_eq!(
        read_act(&extra, &declared()),
        Err(ActRefusal::UndeclaredInput)
    );
}

#[test]
fn a_missing_required_input_is_refused_at_the_act_reader() {
    let wire = bytes_of(r#"{"workflow":"new-task"}"#);
    assert_eq!(read_act(&wire, &declared()), Err(ActRefusal::MissingInput));
}
