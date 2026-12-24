//! The verdict of a strict workflow: the answer of the last call on the path that was taken; nothing that is not a clean answer passes.

mod support;

use fs_kernel_decision::Answer;
use fs_kernel_types::CheckedName as _;
use fs_workflow_run::kit::fake::targets;
use fs_workflow_run::{NoVerdict, Plan, STRICT_STEPS_CEILING, ShapeRefusal, decide_strict};
use support::parsed;

fn plan(steps: &str) -> Plan {
    Plan::read(&parsed(steps)).expect("a plan")
}

fn decide(steps: &str) -> Result<fs_workflow_run::Decision, NoVerdict> {
    futures_executor::block_on(decide_strict(
        &plan(steps),
        &targets(),
        STRICT_STEPS_CEILING,
    ))
}

const WHEN_YES: &str = "            when: '${ $context.first.answer == \"yes\" }'\n";
const WHEN_OPEN: &str = "            when: '${ $context.first.answer == \"open\" }'\n";
/// The runner demands a case for every answer of every operator call, also the last one: this switch covers `second` and ends.
const SECOND_COVERED: &str = "  - last:\n      switch:\n        - yes:\n            when: '${ $context.second.answer == \"yes\" }'\n            then: end\n        - no:\n            when: '${ $context.second.answer == \"no\" }'\n            then: end\n        - open:\n            when: '${ $context.second.answer == \"open\" }'\n            then: end\n";
const WHEN_NO: &str = "            when: '${ $context.first.answer == \"no\" }'\n";

/// AND: the second question is asked only after a yes; a no or an open ends the walk with the answer of the first (the runner demands
/// a case for every answer of an operator: an uncovered answer is refused before the first step).
fn and_chain(first: &str) -> String {
    format!(
        "  - first:\n      call: x:1.0.0@{first}\n  - gate:\n      switch:\n        - ok:\n{WHEN_YES}            then: second\n        - stop:\n{WHEN_NO}            then: end\n        - wait:\n{WHEN_OPEN}            then: end\n  - second:\n      call: x:1.0.0@yes\n{SECOND_COVERED}"
    )
}

#[test]
fn an_and_chain_whose_questions_all_say_yes_decides_yes_by_the_last() {
    let verdict = decide(&and_chain("yes")).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(verdict.answer, Answer::Yes);
    assert_eq!(verdict.by.as_str(), "second");
}

#[test]
fn a_no_in_the_chain_decides_no_by_the_call_that_said_it() {
    let verdict = decide(&and_chain("no")).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(verdict.answer, Answer::No);
    assert_eq!(verdict.by.as_str(), "first");
}

#[test]
fn a_plan_that_is_not_strict_is_refused_as_a_whole_and_never_run() {
    let with_set = "  - first:\n      call: x:1.0.0@yes\n  - keep:\n      set:\n        n: 1\n";
    assert!(matches!(
        decide(with_set),
        Err(NoVerdict::Shape(ShapeRefusal::KindNotAllowed { .. }))
    ));
}

#[test]
fn a_switch_that_no_case_fits_is_a_refusal_not_a_pass() {
    // the answer is `no`, the only case wants `yes`: the run is refused, never "no guard"
    let steps = format!(
        "  - first:\n      call: x:1.0.0@no\n  - gate:\n      switch:\n        - ok:\n{WHEN_YES}            then: second\n  - second:\n      call: x:1.0.0@yes\n"
    );
    assert!(matches!(decide(&steps), Err(NoVerdict::Refused { .. })));
}

#[test]
fn an_open_answer_decides_open_never_yes() {
    let verdict = decide(&and_chain("open")).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(verdict.answer, Answer::Open);
    assert_eq!(verdict.by.as_str(), "first");
}

#[test]
fn an_operator_answer_no_case_covers_is_refused_before_any_step() {
    // the case for `open` is missing: the registry refuses the plan, so an uncovered answer can never decide anything
    let steps = format!(
        "  - first:\n      call: x:1.0.0@yes\n  - gate:\n      switch:\n        - ok:\n{WHEN_YES}            then: second\n        - stop:\n{WHEN_NO}            then: end\n  - second:\n      call: x:1.0.0@yes\n"
    );
    assert!(matches!(decide(&steps), Err(NoVerdict::Refused { .. })));
}
