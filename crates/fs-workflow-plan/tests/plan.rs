//! The plan values: construction, the order helpers and the canonical bytes.

use fs_core_command::WorkflowName;
use fs_core_value::{CheckedName as _, ContextRef};
use fs_workflow_plan::{
    Arg, CallRef, Case, FieldName, Next, PLAN_FORMAT, Plan, SetPart, SetValue, StepAnswer, StepId,
    StepKindWord, TaskStep, Test, TypedValue,
};

fn id(text: &str) -> StepId {
    StepId::parse(text).expect("a step id")
}

fn call() -> CallRef {
    CallRef::parse("build-ai:0.0.18@fs").expect("a call")
}

fn plan_of(steps: Vec<TaskStep>) -> Plan {
    Plan::new(WorkflowName::parse("new-task").expect("a name"), steps)
}

#[test]
fn the_same_plan_gives_the_same_bytes_and_names_its_format() {
    let steps = vec![TaskStep::call_with(
        id("first"),
        call(),
        vec![Arg::literal("title", "x")],
    )];
    let one = plan_of(steps.clone()).canonical().expect("bytes");
    let two = plan_of(steps).canonical().expect("bytes");
    assert_eq!(one, two);
    assert!(
        one.windows(PLAN_FORMAT.len())
            .any(|w| w == PLAN_FORMAT.as_bytes())
    );
}

#[test]
fn a_literal_and_a_reference_that_print_the_same_differ() {
    let text = ".input.title";
    let literal = TaskStep::call_with(id("a"), call(), vec![Arg::literal("t", text)]);
    let reference = TaskStep::call_with(
        id("a"),
        call(),
        vec![Arg::reference("t", ContextRef::parse(text).expect("a ref"))],
    );
    assert_ne!(
        plan_of(vec![literal]).canonical().expect("bytes"),
        plan_of(vec![reference]).canonical().expect("bytes")
    );
}

#[test]
fn an_argument_reads_the_step_a_reference_names_and_a_literal_none() {
    let step = ContextRef::parse(".step.build.result").expect("a ref");
    assert_eq!(Arg::reference("p", step).context_step(), Some("build"));
    assert_eq!(Arg::literal("p", "x").context_step(), None);
    assert_eq!(
        Arg::reference("p", ContextRef::Subject).context_step(),
        None
    );
}

#[test]
fn the_top_level_helpers_skip_the_members_of_a_sequence() {
    let plan = plan_of(vec![
        TaskStep::sequence(id("all"), vec![id("one")]),
        TaskStep::call_with(id("one"), call(), Vec::new()),
        TaskStep::call_with(id("two"), call(), Vec::new()),
    ]);
    assert!(plan.is_top_level(&id("all")));
    assert!(!plan.is_top_level(&id("one")));
    assert_eq!(plan.top_from(1), Some(2));
    assert_eq!(plan.index_of(&id("two")), Some(2));
}

#[test]
fn a_changed_case_or_set_changes_the_bytes() {
    let case = |answer| Case {
        test: Test::Answer {
            of: id("ask"),
            on: answer,
        },
        then: Next::End,
    };
    let switch = |answer| plan_of(vec![TaskStep::switch(id("s"), vec![case(answer)])]);
    assert_ne!(
        switch(StepAnswer::Yes).canonical().expect("bytes"),
        switch(StepAnswer::No).canonical().expect("bytes")
    );
    let mut set = TaskStep::bare(id("keep"), StepKindWord::parse("set").expect("a key"));
    set.set = Some(SetPart {
        field: FieldName::parse("count").expect("a field"),
        value: SetValue::Literal(TypedValue::Whole(1)),
    });
    let mut other = set.clone();
    other.set = Some(SetPart {
        field: FieldName::parse("count").expect("a field"),
        value: SetValue::Literal(TypedValue::Whole(2)),
    });
    assert_ne!(
        plan_of(vec![set]).canonical().expect("bytes"),
        plan_of(vec![other]).canonical().expect("bytes")
    );
}

#[test]
fn a_task_key_outside_the_standard_list_is_refused() {
    assert!(StepKindWord::parse("teleport").is_err());
    assert!(StepKindWord::parse("switch").is_ok());
}
