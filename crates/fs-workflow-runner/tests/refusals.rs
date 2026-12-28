//! The smallest runner, the refusals: checked whole before the first step, the first refusal ends the run.

mod support;

use fs_core_command::CommandAnswer;
use fs_core_command::WorkflowName;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};
use fs_workflow_runner::{
    ArgSource, PlanDigest, PlanError, RunPlan, RunState, StartRefused, StepOutcome,
};
use support::*;

#[test]
fn a_refused_step_ends_the_run_and_nothing_after_it_is_sent() {
    let line = Line::with(Shared {
        refuse: &["create"],
        ..Shared::default()
    });
    let r = runner(line, Log::default(), BOTH);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    let report = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect("a run exists");
    assert_eq!(report.state, RunState::Refused);
    assert_eq!(r.wire().seen().sent.borrow().len(), 1);
    let steps = r.log().steps.borrow();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].1, RunState::Refused);
    assert!(matches!(
        steps[0].0.outcome,
        StepOutcome::Answered(CommandAnswer::Refused(_))
    ));
}

#[test]
fn a_wire_failure_is_a_refused_run_with_its_code() {
    let line = Line::with(Shared {
        drop: &["create"],
        ..Shared::default()
    });
    let r = runner(line, Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    let report = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect("a run exists");
    assert_eq!(report.state, RunState::Refused);
    assert_eq!(
        r.log().steps.borrow()[0].0.outcome,
        StepOutcome::NotSent("wire-closed")
    );
}

#[test]
fn an_input_the_start_did_not_give_refuses_before_any_header_or_step() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step(
        "create",
        vec![("title", ArgSource::Input(param("title")))],
    )]);
    let refused = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::InputMissing);
    assert!(r.log().began.borrow().is_empty());
    assert!(r.wire().seen().sent.borrow().is_empty());
}

#[test]
fn a_subject_the_start_did_not_name_refuses_before_any_header() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![("about", ArgSource::Subject)])]);
    let refused = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::SubjectMissing);
    assert!(r.log().began.borrow().is_empty());
}

#[test]
fn a_later_undeclared_word_refuses_the_whole_plan_before_the_first_step() {
    let r = runner(Line::default(), Log::default(), &["create"]);
    let p = plan(vec![step("create", vec![]), step("link", vec![])]);
    let refused = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::WordUndeclared);
    assert!(r.wire().seen().sent.borrow().is_empty());
    assert!(r.log().began.borrow().is_empty());
}

#[test]
fn a_log_that_refuses_the_header_sends_nothing() {
    let log = Log {
        refuse_begin: true,
        ..Log::default()
    };
    let r = runner(Line::default(), log, BOTH);
    let p = plan(vec![step("create", vec![])]);
    let refused = r
        .run(&Call("person:a"), &p, &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::Log("log-refused"));
    assert!(r.wire().seen().sent.borrow().is_empty());
}

#[test]
fn the_header_names_the_workflow_the_digest_and_the_initiator() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    let began = r.log().began.borrow();
    assert_eq!(began[0].workflow.as_str(), "object.create.direct");
    assert_eq!(began[0].digest.as_bytes(), b"digest");
    assert_eq!(began[0].initiator.canonical(), "person:a");
}

#[test]
fn the_subject_and_inputs_reach_the_step_as_text() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step(
        "create",
        vec![
            ("about", ArgSource::Subject),
            ("note", ArgSource::Literal("x".into())),
        ],
    )]);
    r.run(&Call("person:a"), &p, &start(&[], true))
        .expect("runs");
    assert_eq!(
        r.wire().seen().params.borrow()[0],
        [
            ("about".to_owned(), SUBJECT.to_owned()),
            ("note".to_owned(), "x".to_owned())
        ]
    );
}

#[test]
fn a_plan_has_between_one_and_sixteen_steps() {
    let digest = PlanDigest::of(b"d");
    let name = WorkflowName::parse("a.b").expect("a name");
    assert_eq!(
        RunPlan::new(name.clone(), digest.clone(), vec![]),
        Err(PlanError::Empty)
    );
    let many = vec![step("create", vec![]); 17];
    assert_eq!(RunPlan::new(name, digest, many), Err(PlanError::TooLong));
}

#[test]
fn the_header_keeps_the_word_and_the_setting_that_chose_the_workflow() {
    let r = runner(Line::default(), Log::default(), BOTH);
    let p = plan(vec![step("create", vec![])]);
    let mut by_word = start(&[], false);
    by_word.via = Some(fs_workflow_act::ViaWord {
        module: ModuleName::parse("objects").expect("a module"),
        word: CommandWord::parse("delete").expect("a word"),
        setting: Some("strict".to_owned()),
    });
    r.run(&Call("person:a"), &p, &by_word).expect("runs");
    r.run(&Call("person:a"), &p, &start(&[], false))
        .expect("runs");
    let began = r.log().began.borrow();
    let via = began[0].via.as_ref().expect("a start through a word");
    assert_eq!(
        (
            via.module.as_str(),
            via.word.as_str(),
            via.setting.as_deref()
        ),
        ("objects", "delete", Some("strict"))
    );
    assert!(began[1].via.is_none());
}
