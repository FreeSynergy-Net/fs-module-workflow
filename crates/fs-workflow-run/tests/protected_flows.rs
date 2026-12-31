//! The protected checks, by KIND of flow: the kind is the caller's word and the text must say the same; a flow of a kind must call each
//! required check on EVERY path to its end (a switch that can stop early, a jump over it, a jump back).
//!
//! Pattern: Conformance rows – one test per rule, over the fake port of `protected_support`.

use std::sync::Arc;

mod protected_support;

use fs_kernel_interfaces::object::{Budget, STEPS};
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{FakeLink, NoSource};
use fs_workflow_run::{RunOutcome, Runner, TaskRegistry, UnknownTask};
use protected_support::{SIGNED, plan, required, targets};

#[test]
fn a_flow_of_a_kind_must_call_each_required_check_on_every_path() {
    let noted = Arc::default();
    let targets = targets(&noted);
    let registry = TaskRegistry::standard().with_required(required());
    // missing
    let missing = plan(
        Some("library"),
        "  - one:\n      call: verify-row:1@check\n",
    );
    assert!(matches!(
        registry.check_for(&missing, &targets, "library"),
        Err(UnknownTask::CheckMissing { ref kind, ref name }) if kind == "library" && name == "verify-signature"
    ));
    // present, on every path
    assert!(
        registry
            .check_for(&plan(Some("library"), SIGNED), &targets, "library")
            .is_ok()
    );
    // present but a `then` jumps over it: not on every path
    let skipped = plan(
        Some("library"),
        "  - first:\n      call: verify-row:1@check\n      then: last\n  - sig:\n      call: verify-signature:1@check\n  - last:\n      call: verify-row:1@check\n",
    );
    assert!(matches!(
        registry.check_for(&skipped, &targets, "library"),
        Err(UnknownTask::CheckMissing { .. })
    ));
    // two kinds, two lists
    assert!(matches!(
        registry.check_for(&plan(Some("landing"), SIGNED), &targets, "landing"),
        Err(UnknownTask::CheckMissing { ref name, .. }) if name == "verify-row"
    ));
}

#[test]
fn the_kind_is_the_callers_word_and_the_text_must_say_the_same() {
    let noted = Arc::default();
    let targets = targets(&noted);
    let registry = TaskRegistry::standard().with_required(required());
    // a text that names a weaker kind (no checks required) than the caller asked for is refused, whatever it contains
    let weaker = plan(Some("draft"), "  - one:\n      call: verify-row:1@check\n");
    assert!(matches!(
        registry.check_for(&weaker, &targets, "library"),
        Err(UnknownTask::FlowKindDiffers { ref given, ref wrote }) if given == "library" && wrote == "draft"
    ));
    // a text that names no kind, and a caller that names none
    assert!(matches!(
        registry.check_for(&plan(None, SIGNED), &targets, "library"),
        Err(UnknownTask::FlowKindMissing)
    ));
    assert!(matches!(
        registry.check(&plan(Some("library"), SIGNED), &targets),
        Err(UnknownTask::FlowKindMissing)
    ));
    // a kind the tool does not know
    assert!(matches!(
        registry.check_for(&plan(Some("poem"), SIGNED), &targets, "poem"),
        Err(UnknownTask::FlowKindUnknown { ref kind }) if kind == "poem"
    ));
}

#[test]
fn the_runner_holds_a_flow_to_the_kind_its_caller_gave() {
    let noted = Arc::default();
    let targets = targets(&noted);
    let registry = TaskRegistry::standard().with_required(required());
    let link = FakeLink::default();
    let weaker = plan(Some("draft"), "  - one:\n      call: verify-row:1@check\n");
    let runner = Runner::new(
        &registry,
        &targets,
        &link,
        &NoSource,
        Budget::of(vec![(STEPS, 10)]),
    )
    .as_flow("library");
    assert!(matches!(
        block_on(runner.run_plan(&weaker)).outcome,
        RunOutcome::Refused { .. }
    ));
    // a runner nobody told the kind refuses every flow of a registry that asks for kinds
    let untold = Runner::new(
        &registry,
        &targets,
        &link,
        &NoSource,
        Budget::of(vec![(STEPS, 10)]),
    );
    assert!(matches!(
        block_on(untold.run_plan(&plan(Some("library"), SIGNED))).outcome,
        RunOutcome::Refused { .. }
    ));
    assert!(noted.lock().unwrap().is_empty(), "no check ran");
    let told = Runner::new(
        &registry,
        &targets,
        &link,
        &NoSource,
        Budget::of(vec![(STEPS, 10)]),
    )
    .as_flow("library");
    assert!(
        matches!(
            block_on(told.run_plan(&plan(Some("library"), SIGNED))).outcome,
            RunOutcome::Finished
        ),
        "the honest flow runs"
    );
}

#[test]
fn a_switch_that_can_end_the_flow_before_the_check_does_not_hold_it_on_every_path() {
    let noted = Arc::default();
    let targets = targets(&noted);
    let registry = TaskRegistry::standard().with_required(required());
    // case `stop` ends the flow at once, the other way goes on to the check: the run can end without it
    let skippable = plan(
        Some("library"),
        "  - gate:\n      switch:\n        - stop:\n            when: '${ $context.gate.answer == \"yes\" }'\n            then: end\n        - go:\n            when: '${ $context.gate.answer == \"no\" }'\n            then: rest\n  - rest:\n      call: verify-signature:1@check\n",
    );
    assert!(matches!(
        registry.check_for(&skippable, &targets, "library"),
        Err(UnknownTask::CheckMissing { .. })
    ));
}

#[test]
fn a_last_step_with_a_jump_back_still_ends_the_flow_where_it_ends() {
    let noted = Arc::default();
    let targets = targets(&noted);
    let registry = TaskRegistry::standard().with_required(required());
    // the check is the FIRST step, so every path has it, even though the last step can jump back and can end
    let first = plan(
        Some("library"),
        "  - sig:\n      call: verify-signature:1@check\n  - last:\n      switch:\n        - again:\n            when: '${ $context.sig.answer == \"yes\" }'\n            then: sig\n",
    );
    assert!(registry.check_for(&first, &targets, "library").is_ok());
    // the check is the LAST step and an earlier step jumps back over it to the end: not on every path
    let late = plan(
        Some("library"),
        "  - gate:\n      switch:\n        - out:\n            when: '${ $context.gate.answer == \"yes\" }'\n            then: end\n  - sig:\n      call: verify-signature:1@check\n",
    );
    assert!(matches!(
        registry.check_for(&late, &targets, "library"),
        Err(UnknownTask::CheckMissing { .. })
    ));
}

#[test]
fn a_kind_the_caller_names_is_unknown_when_the_registry_holds_no_list() {
    let noted = Arc::default();
    let targets = targets(&noted);
    // no `with_required`: nothing says what a library flow must call, so the kind is refused, never passed
    let bare = TaskRegistry::standard();
    let flow = plan(
        Some("library"),
        "  - one:\n      call: verify-row:1@check\n",
    );
    assert!(matches!(
        bare.check_for(&flow, &targets, "library"),
        Err(UnknownTask::FlowKindUnknown { ref kind }) if kind == "library"
    ));
    let link = FakeLink::default();
    let runner = Runner::new(
        &bare,
        &targets,
        &link,
        &NoSource,
        Budget::of(vec![(STEPS, 10)]),
    )
    .as_flow("library");
    assert!(matches!(
        block_on(runner.run_plan(&flow)).outcome,
        RunOutcome::Refused { .. }
    ));
    assert!(noted.lock().unwrap().is_empty(), "no check ran");
}
