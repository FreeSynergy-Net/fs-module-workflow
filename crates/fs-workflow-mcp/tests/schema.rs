//! The schema of the start tool: one workflow's declared inputs become `inputs` properties, the subject stays a fixed argument.

use fs_core_command::{ParamName, WorkflowName};
use fs_core_value::{CommandWord, ModuleName};
use fs_workflow_act::DeclaredInput;
use fs_workflow_act_handler::{Resolved, Workflows};
use fs_workflow_mcp::{any_start_schema, start_schema};

struct Known;

impl Workflows<()> for Known {
    fn declared_inputs(&self, name: &WorkflowName) -> Option<Vec<DeclaredInput>> {
        (name.as_str() == "new-task").then(|| {
            vec![
                DeclaredInput::required(ParamName::parse("title").unwrap()),
                DeclaredInput::optional(ParamName::parse("note").unwrap()),
                DeclaredInput::required(ParamName::subject()),
            ]
        })
    }

    fn workflow_for_word(&self, _: &(), _: &ModuleName, _: &CommandWord) -> Option<Resolved> {
        None
    }
}

#[test]
fn the_tool_of_one_workflow_lists_its_declared_inputs() {
    let name = WorkflowName::parse("new-task").unwrap();
    let schema = start_schema(&Known, &name)
        .expect("known")
        .expect("a schema");
    assert!(schema.contains("\"title\""), "{schema}");
    assert!(schema.contains("\"note\""), "{schema}");
    assert!(schema.contains("new-task"), "{schema}");
}

#[test]
fn the_subject_is_a_fixed_argument_and_never_an_input_property() {
    let name = WorkflowName::parse("new-task").unwrap();
    let schema = start_schema(&Known, &name).unwrap().unwrap();
    let value: serde_json_free::Probe = serde_json_free::Probe::of(&schema);
    assert!(value.inputs_have("title"));
    assert!(!value.inputs_have("subject"));
}

#[test]
fn an_unknown_workflow_has_no_tool() {
    let name = WorkflowName::parse("nothing-here").unwrap();
    assert!(start_schema(&Known, &name).is_none());
}

#[test]
fn the_any_tool_offers_a_free_target_and_free_inputs() {
    let schema = any_start_schema().unwrap();
    for key in ["workflow", "module", "word", "subject", "inputs"] {
        assert!(schema.contains(&format!("\"{key}\"")), "{key} in {schema}");
    }
}

/// A tiny reader of the schema text: no JSON library is needed to ask whether the `inputs` object lists a name.
mod serde_json_free {
    pub struct Probe(String);

    impl Probe {
        pub fn of(text: &str) -> Self {
            Self(text.to_owned())
        }

        /// Whether the part of the text after `"inputs"` names the property.
        pub fn inputs_have(&self, name: &str) -> bool {
            self.0
                .split("\"inputs\"")
                .nth(1)
                .is_some_and(|rest| rest.contains(&format!("\"{name}\"")))
        }
    }
}
