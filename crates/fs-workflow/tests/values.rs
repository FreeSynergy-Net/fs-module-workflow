//! The rules of the value objects and of the workflow list, one red proof per rule.
//!
//! Pattern: Rule test – each test is the proof of one rule of the cut (name check, case kept, unknown word kept as foreign, unique id).

use fs_kernel_formats::MediaType;
use fs_kernel_types::WorkflowName;
use fs_kernel_types::{BasicValue, CheckedName, MultilineText, ObjectName, Text, TypeProblem};
use fs_workflow::{
    ActorType, Body, CallRef, Foreign, ForeignReason, GateName, STEP_ID_MAX, Shown, Step,
    StepActor, StepId, StepKindWord, Workflow, WorkflowProblem,
};

fn workflow() -> Workflow {
    let title = Shown::Imported(Text::parse("Land a branch").unwrap());
    Workflow::new(WorkflowName::parse("ff-and-tag").unwrap(), title)
}

#[test]
fn a_dotted_workflow_name_parses() {
    for ok in ["step.land", "object.create.direct", "a1.b2-c3"] {
        assert!(WorkflowName::parse(ok).is_ok(), "{ok}");
    }
    for bad in ["step..land", ".step", "step.", "step.-land", "Step.land"] {
        assert!(WorkflowName::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_workflow_name_is_lower_case_words_joined_by_hyphens() {
    for ok in ["ff-and-tag", "test-run", "cut", "a1-b2"] {
        assert!(WorkflowName::parse(ok).is_ok(), "{ok}");
    }
    for bad in [
        "",
        "Ff-and-tag",
        "ff--tag",
        "ff-",
        "1st",
        "ff tag",
        "ff_tag",
    ] {
        assert!(WorkflowName::parse(bad).is_err(), "{bad}");
    }
    assert_eq!(
        WorkflowName::parse(&"a".repeat(65)),
        Err(TypeProblem::TooLong)
    );
}

#[test]
fn a_step_id_keeps_its_case_and_refuses_control_characters() {
    assert_eq!(StepId::parse("PR-prepare").unwrap().as_str(), "PR-prepare");
    assert_eq!(StepId::parse(""), Err(TypeProblem::Empty));
    assert_eq!(StepId::parse("a\nb"), Err(TypeProblem::Character));
    assert!(StepId::parse(&"x".repeat(STEP_ID_MAX)).is_ok());
    assert_eq!(
        StepId::parse(&"x".repeat(STEP_ID_MAX + 1)),
        Err(TypeProblem::TooLong)
    );
}

#[test]
fn an_unknown_kind_word_is_not_in_the_list_and_the_twelve_are() {
    assert_eq!(StepKindWord::shipped().len(), 12);
    assert!(StepKindWord::parse("switch").is_ok());
    assert_eq!(StepKindWord::parse("teleport"), Err(TypeProblem::NotInList));
}

#[test]
fn the_machine_has_no_actor_kind_key_yet() {
    assert!(StepActor::Person.kind_key().is_some());
    assert!(StepActor::Ai.kind_key().is_some());
    assert!(StepActor::Machine.kind_key().is_none());
    for word in ["human", "ai", "machine"] {
        assert_eq!(StepActor::from_marker(word).unwrap().marker(), word);
    }
    assert_eq!(StepActor::from_marker("robot"), Err(TypeProblem::NotInList));
}

#[test]
fn an_actor_type_is_a_word_of_the_as2_vocabulary() {
    assert_eq!(ActorType::parse("Service").unwrap().word(), "Service");
    assert_eq!(ActorType::parse("service"), Err(TypeProblem::NotInList));
}

#[test]
fn a_gate_name_is_lower_case_words() {
    assert!(GateName::parse("opus-yes").is_ok());
    assert!(GateName::parse("Opus").is_err());
}

#[test]
fn a_call_is_function_version_at_namespace() {
    let call = CallRef::parse("build-ai:0.0.18@fs").unwrap();
    assert_eq!(
        (call.function(), call.version(), call.namespace()),
        ("build-ai", "0.0.18", "fs")
    );
    assert_eq!(call.to_string(), "build-ai:0.0.18@fs");
    for bad in [
        "",
        "build-ai",
        "build-ai@fs",
        "build-ai:0.0.18",
        ":1@fs",
        "a b:1@fs",
    ] {
        assert!(CallRef::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_shipped_reasons_are_valid_words() {
    assert_eq!(ForeignReason::shipped().len(), 5);
}

#[test]
fn a_duplicate_step_id_is_refused_and_the_list_is_unchanged() {
    let mut w = workflow();
    let id = StepId::parse("land").unwrap();
    w.add_step(Step::new(id.clone())).unwrap();
    assert_eq!(
        w.add_step(Step::new(id.clone())),
        Err(WorkflowProblem::DuplicateStep(id))
    );
    assert_eq!(w.steps().len(), 1);
    // case counts: `Land` is another step than `land`
    w.add_step(Step::new(StepId::parse("Land").unwrap()))
        .unwrap();
    assert_eq!(w.steps()[1].position(), 1);
}

#[test]
fn foreign_parts_of_the_workflow_and_of_its_steps_are_counted() {
    let part = || {
        Foreign::new(
            MediaType::new("application/yaml").unwrap(),
            MultilineText::parse("do:\n  - a: {}").unwrap(),
            ForeignReason::parse("not-in-model").unwrap(),
        )
    };
    let mut w = workflow();
    w.foreign.push(part());
    let mut step = Step::new(StepId::parse("a").unwrap());
    step.foreign.push(part());
    step.foreign.push(part());
    w.add_step(step).unwrap();
    assert_eq!(w.foreign_count(), 3);
}

#[test]
fn the_body_is_reserved_and_empty() {
    assert!(workflow().body().is_empty());
    assert_eq!(*workflow().body(), Body::empty());
}

#[test]
fn a_title_may_be_the_name_of_a_text_object() {
    let named: Shown<Text> = Shown::Named(ObjectName::parse("workflow.ff-and-tag.title").unwrap());
    assert!(matches!(named, Shown::Named(_)));
}
