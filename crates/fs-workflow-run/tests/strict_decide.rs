//! The verdict of a strict workflow: the answer of the last call on the path that was taken; nothing that is not a clean answer passes.

mod support;

use fs_kernel_decision::Answer;
use fs_kernel_types::CheckedName as _;
use fs_workflow::Plan;
use fs_workflow_run::kit::fake::targets;
use fs_workflow_run::{NoVerdict, STRICT_STEPS_CEILING, ShapeRefusal, decide_strict, read_plan};
use support::parsed;

fn plan(steps: &str) -> Plan {
    read_plan(&parsed(steps)).expect("a plan")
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
fn a_switch_that_covers_no_answer_of_its_call_is_refused_as_a_whole_not_a_pass() {
    // the only case wants `yes`, the call may answer `no`: the shape check refuses the plan when it is made, never "no guard" at run time
    let steps = format!(
        "  - first:\n      call: x:1.0.0@no\n  - gate:\n      switch:\n        - ok:\n{WHEN_YES}            then: second\n  - second:\n      call: x:1.0.0@yes\n"
    );
    assert!(matches!(
        decide(&steps),
        Err(NoVerdict::Shape(ShapeRefusal::DecisionNotCovered { .. }))
    ));
}

#[test]
fn an_open_answer_is_no_verdict_the_walk_waits_and_a_strict_guard_never_pauses() {
    // `Open` is never `Yes`: the run waits, and waiting is a refusal here (fail closed), never the answer of an earlier call
    match decide(&and_chain("open")) {
        Err(NoVerdict::Refused { at, .. }) => {
            assert_eq!(at.as_ref().map(fs_workflow::StepId::as_str), Some("first"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_operator_answer_no_case_covers_is_refused_when_the_plan_is_checked() {
    // the case for `open` is missing: check_strict carries the runner's rule, so an uncovered answer can never decide anything
    let steps = format!(
        "  - first:\n      call: x:1.0.0@yes\n  - gate:\n      switch:\n        - ok:\n{WHEN_YES}            then: second\n        - stop:\n{WHEN_NO}            then: end\n  - second:\n      call: x:1.0.0@yes\n"
    );
    assert!(matches!(
        decide(&steps),
        Err(NoVerdict::Shape(ShapeRefusal::DecisionNotCovered { .. }))
    ));
}

fn case(word: &str, of: &str, then: &str) -> String {
    format!(
        "        - {word}_{of}:\n            when: '${{ $context.{of}.answer == \"{word}\" }}'\n            then: {then}\n"
    )
}

/// A call is skipped by a jump, and a later switch reads it: its answer is still `open`, no case fits, the walk WAITS. That is no
/// verdict: the answer of the call that did run (`yes`) must never be taken for the verdict of the plan.
#[test]
fn a_walk_that_waits_on_a_skipped_call_is_refused_never_the_answer_of_an_earlier_call() {
    let steps = format!(
        "  - first:\n      call: x:1.0.0@yes\n  - g1:\n      switch:\n{}{}{}  - skipped:\n      call: x:1.0.0@yes\n  - s_skipped:\n      switch:\n{}{}{}  - g2:\n      switch:\n{}{}",
        case("yes", "first", "g2"),
        case("no", "first", "end"),
        case("open", "first", "end"),
        case("yes", "skipped", "end"),
        case("no", "skipped", "end"),
        case("open", "skipped", "end"),
        case("yes", "skipped", "end"),
        case("no", "skipped", "end"),
    );
    assert!(
        matches!(decide(&steps), Err(NoVerdict::Refused { .. })),
        "{:?}",
        decide(&steps)
    );
}
