//! The facts of a step (actor, actor type, kind, gate) are derived from the namespace of its call (the facts column of
//! `data/call-namespaces.txt`); on every shipped flow the derived facts equal the facts its Serverless Workflow text carries.

use std::fs;
use std::path::Path;

use fs_kernel_types::CheckedName as _;
use fs_workflow::{CallRef, Step, StepId};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::{derive_facts, namespaces, switch_facts};

/// The nine shipped flows in the Serverless Workflow form they were converted from: the files that still WRITE the facts, so the derived
/// facts are compared with what an author wrote (the shipped short TOML files never say them).
const WORKFLOWS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../fs-workflow-short/tests/fixtures/serverless-workflow"
);

fn facts(step: &Step) -> String {
    format!(
        "{:?}/{:?}/{:?}/{:?}",
        step.actor, step.actor_type, step.task_kind, step.gate
    )
}

#[test]
fn the_derived_facts_equal_the_facts_of_every_shipped_step() {
    let mut seen = 0;
    for entry in fs::read_dir(WORKFLOWS).expect("the folder") {
        let path = entry.expect("an entry").path();
        let text = fs::read_to_string(&path).expect("a file");
        let workflow = Walker.walk(&text, "shipped.yaml").expect("walks").workflow;
        for step in workflow.steps() {
            let mut derived = Step::new(step.id().clone());
            match &step.call {
                Some(call) => derive_facts(&mut derived, call).expect("a listed namespace"),
                None => switch_facts(&mut derived),
            }
            assert_eq!(
                facts(&derived),
                facts(step),
                "{} {}",
                path.display(),
                step.id()
            );
            seen += 1;
        }
    }
    assert!(seen >= 11, "{seen}");
}

#[test]
fn an_unlisted_namespace_has_no_facts() {
    let mut step = Step::new(StepId::parse("one").expect("id"));
    let call = CallRef::parse("a:1@nowhere").expect("a call");
    assert_eq!(derive_facts(&mut step, &call), Err("nowhere".to_owned()));
    assert!(step.actor.is_none());
}

#[test]
fn every_namespace_has_facts() {
    for namespace in namespaces() {
        let mut step = Step::new(StepId::parse("one").expect("id"));
        let call = CallRef::parse(&format!("a:1@{}", namespace.key)).expect("a call");
        derive_facts(&mut step, &call).expect("listed");
        assert!(
            step.actor.is_some() && step.gate.is_some(),
            "{}",
            namespace.key
        );
    }
    let _ = Path::new(WORKFLOWS);
}

#[test]
fn every_gate_word_of_the_data_file_parses() {
    // the gate is parsed when the file is read (a typo panics there, never becomes "no gate")
    for namespace in namespaces() {
        assert!(!namespace.gate.to_string().is_empty(), "{}", namespace.key);
    }
}
