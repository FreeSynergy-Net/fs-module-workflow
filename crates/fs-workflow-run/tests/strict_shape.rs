//! The strict shape of a workflow that stores a combined operator or a guard (strict-shape card; operator decision of 24.12.2026):
//! read-only (every `call` asks a decision), no `do`, no `set`, no loop (every jump goes forward), bounded, never empty.

mod support;

use fs_kernel_types::CheckedName as _;
use fs_workflow::{Plan, TaskStep};
use fs_workflow_run::kit::fake::targets;
use fs_workflow_run::{CallTargets, STRICT_STEPS_CEILING, ShapeRefusal, check_strict, read_plan};
use std::fmt::Write as _;
use support::parsed;

fn plan(steps: &str) -> Plan {
    read_plan(&parsed(steps)).expect("a plan")
}

fn strict(text: &str) -> Result<(), ShapeRefusal> {
    check_strict(&plan(text), &targets(), STRICT_STEPS_CEILING)
}

const ASK: &str = "  - ask:\n      call: x:1.0.0@yes\n";

/// A switch right after the call `of` (named `id`) with a case for each of yes, no and open, all ending the walk: the runner demands
/// this after EVERY operator call, the last one too, and `check_strict` demands it the same, so a stored guard fails when it is made.
fn covered(id: &str, of: &str) -> String {
    let case = |word: &str| {
        format!(
            "        - {word}:\n            when: '${{ $context.{of}.answer == \"{word}\" }}'\n            then: end\n"
        )
    };
    format!(
        "  - {id}:\n      switch:\n{}{}{}",
        case("yes"),
        case("no"),
        case("open")
    )
}

#[test]
fn a_chain_of_operator_calls_with_forward_jumps_is_strict() {
    let steps = format!(
        "{ASK}  - gate:\n      switch:\n        - ok:\n            when: '${{ $context.ask.answer == \"yes\" }}'\n            then: last\n        - no:\n            when: '${{ $context.ask.answer == \"no\" }}'\n            then: end\n        - open:\n            when: '${{ $context.ask.answer == \"open\" }}'\n            then: end\n  - last:\n      call: x:1.0.0@no\n{}",
        covered("fin", "last")
    );
    assert_eq!(strict(&steps), Ok(()));
}

#[test]
fn the_last_call_without_a_switch_that_covers_yes_no_and_open_is_refused_at_make_time() {
    // the same plan as above, but nothing follows the last call: the runner would refuse it first at run time
    let steps = format!(
        "{ASK}  - gate:\n      switch:\n        - ok:\n            when: '${{ $context.ask.answer == \"yes\" }}'\n            then: last\n        - no:\n            when: '${{ $context.ask.answer == \"no\" }}'\n            then: end\n        - open:\n            when: '${{ $context.ask.answer == \"open\" }}'\n            then: end\n  - last:\n      call: x:1.0.0@no\n"
    );
    assert!(matches!(
        strict(&steps),
        Err(ShapeRefusal::DecisionNotCovered { step }) if step.as_str() == "last"
    ));
}

#[test]
fn a_call_to_a_module_command_is_refused_it_could_write() {
    let steps = format!("{ASK}  - act:\n      call: object.update:0.0.1@fs\n");
    assert!(matches!(
        strict(&steps),
        Err(ShapeRefusal::NotAnOperator { step }) if step.as_str() == "act"
    ));
}

#[test]
fn a_do_and_a_set_are_not_allowed() {
    let nested = "  - a:\n      do:\n        - b:\n            call: x:1.0.0@yes\n";
    assert!(matches!(
        strict(nested),
        Err(ShapeRefusal::KindNotAllowed { .. })
    ));
    let keeps = format!("{ASK}  - keep:\n      set:\n        n: 1\n");
    assert!(matches!(
        strict(&keeps),
        Err(ShapeRefusal::KindNotAllowed { .. })
    ));
}

#[test]
fn a_jump_back_or_to_itself_is_a_loop_and_is_refused() {
    let back = format!("{ASK}  - again:\n      call: x:1.0.0@yes\n      then: ask\n");
    assert!(matches!(
        strict(&back),
        Err(ShapeRefusal::BackJump { step }) if step.as_str() == "again"
    ));
    let own = "  - one:\n      call: x:1.0.0@yes\n      then: one\n";
    assert!(matches!(strict(own), Err(ShapeRefusal::BackJump { .. })));
}

#[test]
fn an_empty_plan_is_refused_never_a_pass_by_emptiness() {
    let empty = Plan::new(
        fs_kernel_types::WorkflowName::parse("strict-empty").expect("a name"),
        Vec::<TaskStep>::new(),
    );
    assert_eq!(
        check_strict(&empty, &targets(), STRICT_STEPS_CEILING),
        Err(ShapeRefusal::Empty)
    );
}

#[test]
fn the_limit_only_lowers_the_ceiling_and_zero_is_not_unlimited() {
    let two = format!("{ASK}  - more:\n      call: x:1.0.0@no\n");
    let two = plan(&two);
    assert_eq!(
        check_strict(&two, &targets(), 1),
        Err(ShapeRefusal::TooLarge { limit: 1 })
    );
    assert_eq!(
        check_strict(&two, &targets(), 0),
        Err(ShapeRefusal::TooLarge { limit: 0 })
    );
    // above the ceiling it is cut to the ceiling, not raised
    let many = (0..=STRICT_STEPS_CEILING).fold(String::new(), |mut text, n| {
        let _ = writeln!(text, "  - s{n}:\n      call: x:1.0.0@yes");
        text
    });
    assert_eq!(
        check_strict(&plan(&many), &targets(), usize::MAX),
        Err(ShapeRefusal::TooLarge {
            limit: STRICT_STEPS_CEILING
        })
    );
}

#[test]
fn a_target_set_without_operators_refuses_every_call() {
    let steps = ASK;
    assert!(matches!(
        check_strict(&plan(steps), &CallTargets::new(), STRICT_STEPS_CEILING),
        Err(ShapeRefusal::NotAnOperator { .. })
    ));
}

#[test]
fn a_plan_of_only_switches_asks_no_decision_and_is_refused() {
    let steps = "  - gate:\n      switch:\n        - ok:\n            when: '${ $context.gate.answer == \"yes\" }'\n            then: end\n";
    assert_eq!(strict(steps), Err(ShapeRefusal::NoDecision));
}

const ASKED: &str = "            when: '${ $context.ask.answer == \"yes\" }'\n";

#[test]
fn a_first_switch_that_jumps_past_the_only_call_to_the_end_is_refused() {
    let steps = format!(
        "  - gate:\n      switch:\n        - ok:\n{ASKED}            then: end\n  - ask:\n      call: x:1.0.0@yes\n"
    );
    assert!(matches!(
        strict(&steps),
        Err(ShapeRefusal::PathWithoutDecision { step }) if step.as_str() == "gate"
    ));
}

#[test]
fn a_case_that_skips_the_only_call_is_refused_at_the_step_that_ends() {
    let steps = format!(
        "  - gate:\n      switch:\n        - skip:\n{ASKED}            then: tail\n        - go:\n{ASKED}            then: ask\n  - ask:\n      call: x:1.0.0@yes\n      then: tail\n  - tail:\n      switch:\n        - done:\n{ASKED}            then: end\n"
    );
    assert!(matches!(
        strict(&steps),
        Err(ShapeRefusal::PathWithoutDecision { step }) if step.as_str() == "tail"
    ));
}

#[test]
fn a_switch_whose_every_case_reaches_a_call_is_strict() {
    let steps = format!(
        "  - gate:\n      switch:\n        - a:\n{ASKED}            then: one\n        - b:\n{ASKED}            then: two\n  - one:\n      call: x:1.0.0@yes\n{}  - two:\n      call: x:1.0.0@no\n{}",
        covered("one_s", "one"),
        covered("two_s", "two")
    );
    assert_eq!(strict(&steps), Ok(()));
}
