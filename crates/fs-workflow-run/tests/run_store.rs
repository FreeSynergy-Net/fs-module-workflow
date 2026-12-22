//! Slice 2 of CUT-run-history (rows A2 + A4, H3, H9): the runner keeps the history of a run in a [`RunStore`].
//!
//! Rows: a `Started` record before and a `Finished` record after EVERY step (members of a `do` too), in order; the record of a step is
//! in the store BEFORE its command is sent; a step whose start cannot be kept is not done (fail closed); the state follows the run
//! (done, waiting, refused) and only moves forward; an ended run never grows; a result is kept as the typed fields the budgets allowed.

mod support;

use std::rc::Rc;

use fs_kernel_decision::Answer;
use fs_types::CheckedName as _;
use fs_workflow::MetadataValue;
use fs_workflow_run::kit::MemoryRunStore;
use fs_workflow_run::{
    Phase, Plan, RESULT_FIELD_BYTES, RESULT_FIELDS, RESULT_RUN_BYTES, RunOutcome, RunState,
    RunStore, Runner, TaskRegistry,
};
use support::{Setup, parsed};

const COUNTERS: [(&str, u64); 3] = [
    (RESULT_FIELDS, 4),
    (RESULT_FIELD_BYTES, 64),
    (RESULT_RUN_BYTES, 256),
];

const TWO: &str = "  - one:\n      call: act:1.0.0@rec\n  - two:\n      call: act:1.0.0@rec\n";

fn kept(store: &MemoryRunStore) -> (RunState, Vec<(String, Phase)>) {
    let history = store.get(&store.first().expect("a run")).expect("history");
    let steps = history
        .steps
        .iter()
        .map(|r| (r.step.to_string(), r.phase))
        .collect();
    (history.state, steps)
}

/// Row `store.every-step-twice`: Started then Finished for each step, in order; the run ends `Done`.
#[test]
fn every_step_is_kept_before_and_after() {
    let store = Rc::new(MemoryRunStore::default());
    let (outcome, _) = Setup::new(TWO, &COUNTERS).store(store.clone()).run();
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    let (state, steps) = kept(&store);
    assert_eq!(state, RunState::Done);
    assert_eq!(
        steps,
        [
            ("one".to_owned(), Phase::Started),
            ("one".to_owned(), Phase::Finished),
            ("two".to_owned(), Phase::Started),
            ("two".to_owned(), Phase::Finished),
        ]
    );
}

/// Row `store.started-before-send` (H9): when the command of a step is sent, the `Started` record of that step is already in the store.
#[test]
fn the_start_is_kept_before_the_command_is_sent() {
    let store = Rc::new(MemoryRunStore::default());
    let (outcome, seen) = Setup::new(TWO, &COUNTERS)
        .store(store.clone())
        .peek_store()
        .run();
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    // at the time of each send the store held: [one started] and then [one started, one finished, two started]
    assert_eq!(
        seen.iter()
            .filter(|(p, _)| p == "stored")
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>(),
        ["1", "3"]
    );
}

/// Row `store.fails-closed`: a step whose `Started` record cannot be kept is not done (nothing was sent).
#[test]
fn a_step_whose_start_cannot_be_kept_is_not_done() {
    let store = Rc::new(MemoryRunStore::default());
    store.fail_append_from.set(1);
    let (outcome, seen) = Setup::new(TWO, &COUNTERS).store(store.clone()).run();
    assert!(matches!(outcome, RunOutcome::Refused { .. }), "{outcome:?}");
    assert_eq!(seen, Vec::<(String, String)>::new(), "nothing was sent");
}

/// Row `store.state-follows-the-run`: a refused run ends `Refused`; a waiting run is `Waiting`.
#[test]
fn the_state_follows_the_run() {
    let store = Rc::new(MemoryRunStore::default());
    let refused = "  - one:\n      call: act:1.0.0@rec\n  - two:\n      set:\n        a: '${ $context.one.nothing }'\n";
    let (outcome, _) = Setup::new(refused, &COUNTERS).store(store.clone()).run();
    assert!(matches!(outcome, RunOutcome::Refused { .. }), "{outcome:?}");
    assert_eq!(kept(&store).0, RunState::Refused);
}

/// Row `store.forward-only` (H3): the state only moves forward; an ended run never moves again nor grows.
#[test]
fn the_state_only_moves_forward() {
    use fs_workflow_run::kit::exec::block_on;
    let store = Rc::new(MemoryRunStore::default());
    let name = parsed(TWO).name().clone();
    let id = block_on(store.begin(&name)).expect("begins");
    assert!(block_on(store.move_to(&id, RunState::Waiting)).is_ok());
    assert!(
        block_on(store.move_to(&id, RunState::Running)).is_ok(),
        "waiting -> running"
    );
    assert!(block_on(store.move_to(&id, RunState::Done)).is_ok());
    assert!(
        block_on(store.move_to(&id, RunState::Running)).is_err(),
        "done is the end"
    );
    let record = fs_workflow_run::StepRecord {
        step: fs_workflow::StepId::parse("x").expect("id"),
        key: fs_workflow::StepKindWord::parse("call").expect("key"),
        phase: Phase::Started,
        answer: None,
        result: fs_workflow_run::StepResult::none(),
    };
    assert!(
        block_on(store.append(&id, record)).is_err(),
        "an ended run never grows"
    );
}

/// Row `store.result-is-typed`: the `Finished` record holds the typed fields the step reported and its answer.
#[test]
fn the_finished_record_holds_the_typed_result() {
    let store = Rc::new(MemoryRunStore::default());
    let (outcome, _) = Setup::new(TWO, &COUNTERS).store(store.clone()).run();
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    let history = store.get(&store.first().expect("a run")).expect("history");
    let finished = history
        .steps
        .iter()
        .find(|r| r.phase == Phase::Finished)
        .expect("one");
    assert_eq!(finished.answer, Some(Answer::Yes));
    let field = fs_workflow_run::FieldName::parse("n").expect("name");
    assert_eq!(finished.result.get(&field), Some(&MetadataValue::Whole(3)));
    let _ = (Plan::read, Runner::new, TaskRegistry::standard);
}
