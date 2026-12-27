//! A reference into the answer of an earlier step: read only backwards, resolved from the real answer, never an empty text, never a
//! secret.

mod support;

use fs_core_value::{BasicType, FieldPath};
use fs_workflow_runner::{ArgSource, PlanError, RunPlan, RunState, StartRefused, StepOutcome};
use support::*;

fn field(text: &str) -> FieldPath {
    FieldPath::parse(text).expect("a field")
}

fn reading(earlier: usize, text: &str) -> ArgSource {
    ArgSource::Step {
        earlier,
        field: field(text),
    }
}

fn digest_plan(steps: Vec<fs_workflow_runner::CallStep>) -> Result<RunPlan, PlanError> {
    RunPlan::new(
        fs_core_command::WorkflowName::parse("object.create.direct").expect("a name"),
        fs_workflow_runner::PlanDigest::of(b"digest"),
        steps,
    )
}

#[test]
fn a_plan_refuses_a_reference_to_the_step_itself_or_to_a_later_step() {
    let itself = digest_plan(vec![step("create", vec![("a", reading(0, "id"))])]);
    assert_eq!(itself.err(), Some(PlanError::ForwardReference));
    let later = digest_plan(vec![
        step("create", vec![("a", reading(1, "id"))]),
        step("link", vec![]),
    ]);
    assert_eq!(later.err(), Some(PlanError::ForwardReference));
    let earlier = digest_plan(vec![
        step("create", vec![]),
        step("link", vec![("a", reading(0, "id"))]),
    ]);
    assert!(earlier.is_ok());
}

#[test]
fn the_id_of_an_earlier_answer_is_the_text_of_the_argument() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![
        step("create", vec![]),
        step("link", vec![("target", reading(0, "id"))]),
    ]);
    let report = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(report.state, RunState::Done);
    assert_eq!(
        r.wire().seen().params.borrow()[1],
        [("target".to_owned(), SUBJECT.to_owned())]
    );
}

#[test]
fn a_field_the_answer_does_not_have_stops_the_run_and_names_step_and_field() {
    for text in ["name", "id.more", "value"] {
        let r = runner(Line::default(), Log::default(), BOTH);
        let p = plan(vec![
            step("create", vec![]),
            step("link", vec![("target", reading(0, text))]),
        ]);
        let report = r
            .run(&Call("person:a"), &p, &start(&[], false))
            .expect("the run exists");
        assert_eq!(report.state, RunState::Refused, "{text}");
        assert_eq!(
            r.wire().seen().sent.borrow().len(),
            1,
            "nothing is sent for the step"
        );
        let steps = r.log().steps.borrow();
        assert_eq!(
            steps[1].0.outcome,
            StepOutcome::Unresolved {
                code: "unresolved-reference",
                from: 1,
                field: text.to_owned()
            },
            "{text}"
        );
    }
}

#[test]
fn an_output_answer_has_the_field_value_and_a_secret_never_becomes_text() {
    let plain = Shared {
        outputs: &[("create", BasicType::Text)],
        ..Shared::default()
    };
    let r = runner(Line::with(plain), Log::default(), BOTH);
    let p = plan(vec![
        step("create", vec![]),
        step("link", vec![("target", reading(0, "value"))]),
    ]);
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    assert_eq!(
        r.wire().seen().params.borrow()[1],
        [("target".to_owned(), "value-text".to_owned())]
    );

    let secret = Shared {
        outputs: &[("create", BasicType::Secret)],
        ..Shared::default()
    };
    let r = runner(Line::with(secret), Log::default(), BOTH);
    let report = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect("the run exists");
    assert_eq!(report.state, RunState::Refused);
    assert_eq!(r.wire().seen().sent.borrow().len(), 1);
    assert_eq!(
        r.log().steps.borrow()[0].0.outcome,
        StepOutcome::SecretWithheld,
        "the record never holds the secret"
    );
    assert!(matches!(
        r.log().steps.borrow()[1].0.outcome,
        StepOutcome::Unresolved {
            code: "secret-in-reference",
            ..
        }
    ));
}

#[test]
fn a_missing_input_is_still_refused_before_anything_is_sent() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![
        step("create", vec![]),
        step("link", vec![("t", ArgSource::Input(param("title")))]),
    ]);
    assert_eq!(
        r.run(&Call("person:a"), &p, &start(&[], false)).err(),
        Some(StartRefused::InputMissing)
    );
    assert!(r.wire().seen().sent.borrow().is_empty());
}
