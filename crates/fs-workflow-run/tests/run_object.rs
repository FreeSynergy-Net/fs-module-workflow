//! Rows of the run as an object (a dispatch "check a repository" references it): the states `Failed` and `Lost`, forward-only moves
//! (an ended run never moves again), `Lost` only by its own word, the result written once, and the header that keeps the subject, the
//! consent and the commit. Every row runs over BOTH stores (the fake and the record store over the fake host), so they judge alike.

use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow::{StepId, StepKindWord};
use fs_workflow_run::kit::{MemoryRunRecords, MemoryRunStore};
use fs_workflow_run::{
    CommitId, RecordName, RecordRunStore, RunId, RunOrigin, RunState, RunStore, StepEnd,
    StepRecord, StepResult, WorkflowDigest,
};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn block<T>(future: impl std::future::Future<Output = T>) -> T {
    futures_executor::block_on(future)
}

fn origin() -> RunOrigin {
    RunOrigin::new(
        WorkflowDigest::parse(&"a".repeat(64)).expect("a digest"),
        ProfileRef::named("run.profile").expect("a profile"),
    )
}

fn begin(store: &impl RunStore) -> RunId {
    let name = WorkflowName::parse("kit.flow").expect("a name");
    block(store.begin(&name, origin())).expect("a run")
}

fn state(store: &impl RunStore, run: &RunId) -> RunState {
    block(store.history(run))
        .expect("history")
        .expect("a run")
        .state
}

fn end_record() -> StepRecord {
    StepRecord::Finished {
        step: StepId::parse("one").expect("a step"),
        key: StepKindWord::parse("call").expect("a key"),
        end: StepEnd::Continued,
        answer: None,
        result: StepResult::none(),
    }
}

fn started_record() -> StepRecord {
    StepRecord::Started {
        step: StepId::parse("one").expect("a step"),
        key: StepKindWord::parse("call").expect("a key"),
    }
}

/// Ends a fresh run in `to` the way a runner does (a started and a finished record, one write for the end).
fn end_in(store: &impl RunStore, to: RunState) -> RunId {
    let run = begin(store);
    block(store.append(&run, started_record())).expect("started");
    block(store.finish(&run, end_record(), to)).expect("finished");
    assert_eq!(state(store, &run), to);
    run
}

fn the_states_are_forward_only(store: &impl RunStore) {
    // second done refused
    let done = end_in(store, RunState::Done);
    assert!(block(store.move_to(&done, RunState::Done)).is_err());
    // done -> running refused
    assert!(block(store.move_to(&done, RunState::Running)).is_err());
    assert!(block(store.move_to(&done, RunState::Waiting)).is_err());
    // failed -> anything refused
    let failed = end_in(store, RunState::Failed);
    for to in [
        RunState::Running,
        RunState::Waiting,
        RunState::Done,
        RunState::Failed,
        RunState::Refused,
        RunState::Lost,
    ] {
        assert!(block(store.move_to(&failed, to)).is_err(), "{to:?}");
    }
    assert!(block(store.mark_lost(&failed)).is_err());
    assert!(block(store.append(&failed, started_record())).is_err());
    assert_eq!(state(store, &failed), RunState::Failed);
    // refused is over too
    let refused = end_in(store, RunState::Refused);
    assert!(block(store.move_to(&refused, RunState::Running)).is_err());
    assert!(block(store.mark_lost(&refused)).is_err());
    // running <-> waiting stays
    let run = begin(store);
    block(store.move_to(&run, RunState::Waiting)).expect("waiting");
    block(store.move_to(&run, RunState::Running)).expect("running");
}

fn lost_only_from_waiting_or_running_and_not_by_a_move(store: &impl RunStore) {
    let running = begin(store);
    // the step is open, so the finish below fails for its target only
    block(store.append(&running, started_record())).expect("started");
    assert!(block(store.move_to(&running, RunState::Lost)).is_err());
    assert!(block(store.finish(&running, end_record(), RunState::Lost)).is_err());
    assert_eq!(state(store, &running), RunState::Running);
    block(store.mark_lost(&running)).expect("a running run may be lost");
    assert_eq!(state(store, &running), RunState::Lost);

    let waiting = begin(store);
    block(store.move_to(&waiting, RunState::Waiting)).expect("waiting");
    block(store.mark_lost(&waiting)).expect("a waiting run may be lost");
    // lost never moves again
    for to in [
        RunState::Running,
        RunState::Waiting,
        RunState::Done,
        RunState::Lost,
    ] {
        assert!(block(store.move_to(&waiting, to)).is_err(), "{to:?}");
    }
    assert!(block(store.mark_lost(&waiting)).is_err());
    assert!(block(store.append(&waiting, started_record())).is_err());

    let done = end_in(store, RunState::Done);
    assert!(block(store.mark_lost(&done)).is_err());
    assert_eq!(state(store, &done), RunState::Done);
}

fn the_result_is_written_once_and_only_when_done_or_failed(store: &impl RunStore) {
    let run = begin(store);
    // not before the end
    assert!(block(store.set_result(&run, RecordName::of("res-1"))).is_err());
    block(store.append(&run, started_record())).expect("started");
    block(store.finish(&run, end_record(), RunState::Done)).expect("done");
    block(store.set_result(&run, RecordName::of("res-1"))).expect("the first write");
    assert!(block(store.set_result(&run, RecordName::of("res-2"))).is_err());
    let history = block(store.history(&run)).expect("history").expect("a run");
    assert_eq!(history.result, Some(RecordName::of("res-1")));

    let failed = end_in(store, RunState::Failed);
    block(store.set_result(&failed, RecordName::of("res-3"))).expect("failed holds a result");

    // a refused or lost run produced nothing
    let refused = end_in(store, RunState::Refused);
    assert!(block(store.set_result(&refused, RecordName::of("res-4"))).is_err());
    let lost = begin(store);
    block(store.mark_lost(&lost)).expect("lost");
    assert!(block(store.set_result(&lost, RecordName::of("res-5"))).is_err());
}

fn the_header_keeps_subject_consent_and_commit(store: &impl RunStore) {
    let name = WorkflowName::parse("kit.flow").expect("a name");
    let wanted = origin()
        .about(RecordName::of("repo-1"))
        .consented(RecordName::of("consent-1"))
        .at_commit(CommitId::parse(COMMIT).expect("a commit"));
    let run = block(store.begin(&name, wanted.clone())).expect("a run");
    let history = block(store.history(&run)).expect("history").expect("a run");
    assert_eq!(history.origin, wanted);
    assert_eq!(history.origin.subject(), Some(&RecordName::of("repo-1")));
    assert_eq!(history.origin.commit().map(CommitId::as_str), Some(COMMIT));
    // a plain run has none of the three
    let plain = begin(store);
    let history = block(store.history(&plain))
        .expect("history")
        .expect("a run");
    assert!(history.origin.subject().is_none() && history.origin.consent().is_none());
    assert!(history.origin.commit().is_none() && history.result.is_none());
}

fn all_rows(store: &impl RunStore) {
    the_states_are_forward_only(store);
    lost_only_from_waiting_or_running_and_not_by_a_move(store);
    the_result_is_written_once_and_only_when_done_or_failed(store);
    the_header_keeps_subject_consent_and_commit(store);
}

#[test]
fn the_fake_store_holds_the_run_rows() {
    all_rows(&MemoryRunStore::default());
}

#[test]
fn the_record_store_holds_the_run_rows() {
    let host = MemoryRunRecords::default();
    all_rows(&RecordRunStore::new(&host));
}

/// Only a full lower-case 40-hex commit is a commit: short ids, upper case, a branch word, a longer text and an empty text are refused.
#[test]
fn a_bad_commit_text_is_refused() {
    assert!(CommitId::parse(COMMIT).is_some());
    for bad in [
        "",
        "main",
        "0123456",
        &COMMIT.to_uppercase(),
        &COMMIT[..39],
        &format!("{COMMIT}0"),
        &format!("{}g", &COMMIT[..39]),
        &format!(" {}", &COMMIT[..39]),
    ] {
        assert!(CommitId::parse(bad).is_none(), "{bad:?}");
    }
}

/// A stored header with a commit that is not 40 lower-case hex reads back as a broken record, never as a run without a commit.
#[test]
fn a_stored_header_with_a_bad_commit_is_a_broken_record() {
    use fs_workflow::MetadataValue;
    use fs_workflow_run::{Given, NewRecord, Op, RUN_KIND, RunRecords, Stamp};
    let host = MemoryRunRecords::default();
    let made = block(host.write(vec![Op::Create(NewRecord {
        kind: RUN_KIND,
        fields: vec![
            (
                "workflow",
                Given::Value(MetadataValue::Text("kit.flow".into())),
            ),
            ("digest", Given::Value(MetadataValue::Text("a".repeat(64)))),
            (
                "profile",
                Given::Value(MetadataValue::Text("run.profile".into())),
            ),
            ("state", Given::Value(MetadataValue::Text("running".into()))),
            ("initiator", Given::Stamped(Stamp::Initiator)),
            ("started", Given::Stamped(Stamp::Now)),
            ("commit", Given::Value(MetadataValue::Text("main".into()))),
        ],
        names: &[],
        parts: Vec::new(),
    })]))
    .expect("a record");
    let store = RecordRunStore::new(&host);
    let run = RunId::of(made[0].as_str());
    assert!(block(store.history(&run)).is_err());
}
