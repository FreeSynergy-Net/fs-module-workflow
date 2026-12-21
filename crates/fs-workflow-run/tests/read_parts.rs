//! `TaskStep::read` takes the parts the standard `Step` has no field for from a REAL parsed workflow (the format package walks it).

use fs_kernel_decision::Answer;
use fs_types::CheckedName;
use fs_workflow::{StepId, Workflow};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::{Next, Plan, TaskStep, UnknownTask};

fn parsed(text: &str) -> Workflow {
    Walker
        .walk(text, "sample.yaml")
        .expect("a workflow")
        .workflow
}

fn id(text: &str) -> StepId {
    StepId::parse(text).expect("an id")
}

fn plan() -> Plan {
    Plan::read(&parsed(include_str!("fixtures/steps.yaml"))).expect("a plan")
}

#[test]
fn arguments_are_read_in_order_as_text() {
    let plan = plan();
    let ask = plan.get(&id("ask")).expect("the step");
    let with: Vec<_> = ask
        .with
        .iter()
        .map(|v| (v.path.as_str(), v.text.as_str()))
        .collect();
    assert_eq!(
        with,
        [
            ("text", "common.delete"),
            ("count", "2"),
            ("strict", "true")
        ]
    );
}

#[test]
fn a_do_body_is_the_ordered_ids() {
    let plan = plan();
    let group = plan.get(&id("group")).expect("the step");
    assert_eq!(group.body, [id("first"), id("second")]);
    assert_eq!(group.then, Some(Next::End));
}

#[test]
fn switch_cases_name_the_answer_and_the_target() {
    let plan = plan();
    let route = plan.get(&id("route")).expect("the step");
    let cases: Vec<_> = route.cases.iter().map(|c| (&c.of, c.on, &c.then)).collect();
    assert_eq!(
        cases,
        [
            (&id("ask"), Answer::Yes, &Next::Goto(id("group"))),
            (&id("ask"), Answer::No, &Next::End),
            (&id("ask"), Answer::Open, &Next::End),
        ]
    );
}

#[test]
fn a_flow_continue_is_read_as_continue() {
    let plan = plan();
    assert_eq!(
        plan.get(&id("second")).expect("the step").then,
        Some(Next::Continue)
    );
}

fn refused(task: &str) -> UnknownTask {
    let text = format!(
        "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: bad\n  version: 0.0.1\ndo:\n  - one:\n{task}"
    );
    Plan::read(&parsed(&text)).expect_err("a refused part")
}

#[test]
fn a_part_outside_the_closed_shapes_is_refused() {
    let expression = "      call: a:1@fs\n      with:\n        id: '${ .id }'\n";
    assert!(matches!(
        refused(expression),
        UnknownTask::BadPart { part: "with", .. }
    ));
    let test =
        "      switch:\n        - x:\n            when: '${ .a > 1 }'\n            then: end\n";
    assert!(matches!(
        refused(test),
        UnknownTask::BadPart { part: "switch", .. }
    ));
    let target = "      call: a:1@fs\n      then: [a]\n";
    assert!(matches!(
        refused(target),
        UnknownTask::BadPart { part: "then", .. }
    ));
}

#[test]
fn a_step_without_arguments_reads_bare() {
    let step =
        TaskStep::read(&parsed(include_str!("fixtures/steps.yaml")).steps()[3]).expect("a step");
    assert!(step.with.is_empty() && step.body.is_empty() && step.cases.is_empty());
}
