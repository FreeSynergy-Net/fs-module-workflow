//! The plan holds nested `do` bodies FLAT: every step is a place of one list, a `do` names its members by id, and a member of a member is
//! a member of the plan too. The ids of nested steps are the path of names (`work.inner.check`).
//!
//! Pattern: Scenario test over a hand-flattened plan (the shape of the old `nested.yaml` fixture, two levels, sibling references in `then`
//! and in a `switch` test). What turns a nested file into these ids is the importer's work; this crate holds and reads the flat shape.

use fs_core_command::WorkflowName;
use fs_core_value::CheckedName as _;
use fs_workflow_plan::{CallRef, Case, Next, Plan, StepAnswer, StepId, TaskStep, Test};

fn id(text: &str) -> StepId {
    StepId::parse(text).expect("a step id")
}

fn call() -> CallRef {
    CallRef::parse("object.update:0.0.1@fs").expect("a call")
}

fn work(step: &str) -> TaskStep {
    TaskStep::call_with(id(step), call(), Vec::new())
}

fn answer(of: &str) -> Test {
    Test::Answer {
        of: id(of),
        on: StepAnswer::Yes,
    }
}

/// `ask`, `route`, then `work` with the members `prepare`, `inner` (with `check`, `finish`), `ask`, `gate`, in file order, depth first.
fn nested() -> Plan {
    let ids = |names: &[&str]| names.iter().map(|n| id(n)).collect::<Vec<_>>();
    let route = TaskStep::switch(
        id("route"),
        vec![Case {
            test: answer("ask"),
            then: Next::Goto(id("work")),
        }],
    );
    let gate = TaskStep::switch(
        id("work.gate"),
        vec![Case {
            test: answer("work.ask"),
            then: Next::Goto(id("work.prepare")),
        }],
    );
    Plan::new(
        WorkflowName::parse("nested-flow").expect("a name"),
        vec![
            work("ask"),
            route,
            TaskStep::sequence(
                id("work"),
                ids(&["work.prepare", "work.inner", "work.ask", "work.gate"]),
            ),
            work("work.prepare"),
            TaskStep::sequence(
                id("work.inner"),
                ids(&["work.inner.check", "work.inner.finish"]),
            ),
            work("work.inner.check"),
            work("work.inner.finish"),
            work("work.ask"),
            gate,
        ],
    )
}

fn ids_of(plan: &Plan) -> Vec<String> {
    plan.steps.iter().map(|s| s.id.to_string()).collect()
}

#[test]
fn nested_bodies_are_flat_steps_in_file_order() {
    assert_eq!(
        ids_of(&nested()),
        [
            "ask",
            "route",
            "work",
            "work.prepare",
            "work.inner",
            "work.inner.check",
            "work.inner.finish",
            "work.ask",
            "work.gate",
        ]
    );
}

#[test]
fn a_member_of_a_member_is_no_place_of_the_plan_itself() {
    let plan = nested();
    for top in ["ask", "route", "work"] {
        assert!(plan.is_top_level(&id(top)), "{top}");
    }
    for member in [
        "work.prepare",
        "work.inner",
        "work.inner.check",
        "work.inner.finish",
        "work.ask",
        "work.gate",
    ] {
        assert!(!plan.is_top_level(&id(member)), "{member}");
    }
    assert_eq!(plan.top_from(0), Some(0));
    assert_eq!(plan.top_from(2), Some(2));
    assert_eq!(
        plan.top_from(3),
        None,
        "everything after `work` runs inside it"
    );
}

#[test]
fn the_plan_reads_flat_bodies_and_sibling_references() {
    let plan = nested();
    let body = |name: &str| -> Vec<String> {
        plan.get(&id(name))
            .expect("the step")
            .body
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(
        body("work"),
        ["work.prepare", "work.inner", "work.ask", "work.gate"]
    );
    assert_eq!(
        body("work.inner"),
        ["work.inner.check", "work.inner.finish"]
    );
    let gate = plan.get(&id("work.gate")).expect("work.gate");
    assert_eq!(gate.cases[0].test, answer("work.ask"));
    assert_eq!(gate.cases[0].then, Next::Goto(id("work.prepare")));
    assert_eq!(gate.cases[0].test.reads(), [&id("work.ask")]);
    let outer = plan.get(&id("route")).expect("route");
    assert_eq!(
        outer.cases[0].test,
        answer("ask"),
        "an outer test is left as written"
    );
    assert_eq!(outer.cases[0].then, Next::Goto(id("work")));
}

#[test]
fn the_same_flat_plan_has_the_same_bytes_every_time_and_an_added_id_changes_them() {
    assert_eq!(nested(), nested());
    assert_eq!(
        nested().canonical().expect("bytes"),
        nested().canonical().expect("bytes")
    );
    let mut longer = nested();
    longer.steps.push(work("extra"));
    assert_eq!(
        ids_of(&longer)[..9],
        ids_of(&nested())[..],
        "the ids before are untouched"
    );
    assert_eq!(ids_of(&longer).last().map(String::as_str), Some("extra"));
    assert_ne!(
        longer.canonical().expect("bytes"),
        nested().canonical().expect("bytes")
    );
}

#[test]
fn a_dotted_id_and_its_parts_are_different_steps_and_the_case_is_kept() {
    let steps = vec![work("a"), work("a.b"), work("a.b.c"), work("A.b")];
    let plan = Plan::new(WorkflowName::parse("dots").expect("a name"), steps);
    for (at, step) in plan.steps.iter().enumerate() {
        assert_eq!(plan.index_of(&step.id), Some(at), "{}", step.id);
    }
    assert_eq!(
        plan.get(&id("a.b")).map(|s| s.id.to_string()).as_deref(),
        Some("a.b")
    );
}
