//! Rows M1-M3 of pair 1 (CUT-run-step-kind) for the run store over host records, against the fake host.
//!
//! M1: a step reached twice gets two instances (position stamped by the host at STARTED, no gap); a finished for an unknown position
//! or a second finished is refused. M2: whether a run exists and is ended comes from the STORED record: a new adapter appends to an old
//! waiting run, an ended run is refused. M3: two append-only records per step; `history` refuses a finished without its started, a
//! double finished and a gap; a write the host refuses changes nothing.

use fs_kernel_decision::Answer;
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow::FieldName;
use fs_workflow::{MetadataValue, StepId, StepKindWord};
use fs_workflow_run::kit::MemoryRunRecords;
use fs_workflow_run::{
    Given, NewRecord, Op, RUN_KIND, RecordName, RecordRunStore, RunId, RunOrigin, RunRecords,
    RunState, RunStore, STEP_KIND, Stamp, StepEnd, StepRecord, StepResult, WorkflowDigest,
};

fn block<T>(future: impl std::future::Future<Output = T>) -> T {
    futures_executor::block_on(future)
}

fn origin() -> RunOrigin {
    RunOrigin::new(
        WorkflowDigest::parse(&"a".repeat(64)).expect("a digest"),
        ProfileRef::named("run.profile").expect("a profile"),
    )
}

fn start(store: &RecordRunStore<&MemoryRunRecords>) -> RunId {
    let name = WorkflowName::parse("kit.flow").expect("a name");
    block(store.begin(&name, origin())).expect("a run")
}

fn step(name: &str) -> StepId {
    StepId::parse(name).expect("a step")
}

fn key() -> StepKindWord {
    StepKindWord::parse("call").expect("a key")
}

fn started(name: &str) -> StepRecord {
    StepRecord::Started {
        step: step(name),
        key: key(),
    }
}

fn finished(name: &str, end: StepEnd) -> StepRecord {
    StepRecord::Finished {
        step: step(name),
        key: key(),
        end,
        answer: None,
        result: StepResult::none(),
    }
}

fn positions(host: &MemoryRunRecords) -> Vec<(String, i64)> {
    host.all()
        .iter()
        .filter(|r| r.kind == STEP_KIND)
        .map(|r| {
            (
                r.text("phase").expect("a phase").to_owned(),
                r.whole("position").expect("a position"),
            )
        })
        .collect()
}

/// A run is a header record plus one record per step phase; the history reads back what was appended, with typed results.
#[test]
fn history_reads_back_what_was_appended() {
    let host = MemoryRunRecords::default();
    let store = RecordRunStore::new(&host);
    let run = start(&store);
    block(store.append(&run, started("one"))).expect("started");
    let result = StepResult::none()
        .with(
            FieldName::parse("count").expect("a name"),
            MetadataValue::Whole(3),
        )
        .expect("a field");
    let done = StepRecord::Finished {
        step: step("one"),
        key: key(),
        end: StepEnd::Continued,
        answer: Some(Answer::Yes),
        result,
    };
    block(store.append(&run, done.clone())).expect("finished");
    let history = block(store.history(&run)).expect("read").expect("a run");
    assert_eq!(history.state, RunState::Running);
    assert_eq!(history.steps, vec![started("one"), done]);
    assert_eq!(history.origin, origin());
}

/// M1: the same step reached twice gives two instances; the host stamps 1, 2 at STARTED; each finished closes its own.
#[test]
fn a_step_reached_twice_gets_two_instances() {
    let host = MemoryRunRecords::default();
    let store = RecordRunStore::new(&host);
    let run = start(&store);
    for _ in 0..2 {
        block(store.append(&run, started("again"))).expect("started");
        block(store.append(&run, finished("again", StepEnd::Continued))).expect("finished");
    }
    assert_eq!(
        positions(&host),
        [
            ("started".into(), 1),
            ("finished".into(), 1),
            ("started".into(), 2),
            ("finished".into(), 2)
        ]
    );
    let history = block(store.history(&run)).expect("read").expect("a run");
    assert_eq!(history.steps.len(), 4);
}

/// M1: a finished for a step that has no open started is refused; a second finished is refused.
#[test]
fn a_finished_without_an_open_started_is_refused() {
    let host = MemoryRunRecords::default();
    let store = RecordRunStore::new(&host);
    let run = start(&store);
    assert!(block(store.append(&run, finished("never", StepEnd::Continued))).is_err());
    block(store.append(&run, started("one"))).expect("started");
    block(store.append(&run, finished("one", StepEnd::Continued))).expect("finished");
    assert!(block(store.append(&run, finished("one", StepEnd::Continued))).is_err());
    // a finished of ANOTHER step does not close the open one
    block(store.append(&run, started("two"))).expect("started");
    assert!(block(store.append(&run, finished("one", StepEnd::Continued))).is_err());
}

/// M2: the run is judged from its STORED record: a new adapter appends to the old waiting run; an ended run never grows.
#[test]
fn a_new_adapter_continues_a_waiting_run_and_an_ended_run_is_closed() {
    let host = MemoryRunRecords::default();
    let run = {
        let first = RecordRunStore::new(&host);
        let run = start(&first);
        block(first.append(&run, started("ask"))).expect("started");
        block(first.append(&run, finished("ask", StepEnd::Waiting))).expect("finished");
        block(first.move_to(&run, RunState::Waiting)).expect("waiting");
        run
    };
    let second = RecordRunStore::new(&host);
    block(second.move_to(&run, RunState::Running)).expect("running again");
    block(second.append(&run, started("next"))).expect("a restarted adapter appends");
    block(second.append(&run, finished("next", StepEnd::Continued))).expect("finished");
    block(second.move_to(&run, RunState::Done)).expect("done");
    assert!(block(second.append(&run, started("late"))).is_err());
    assert!(block(second.move_to(&run, RunState::Running)).is_err());
    assert!(block(second.append(&RunId::of("rec-99"), started("x"))).is_err());
    assert_eq!(
        block(second.history(&RunId::of("rec-99"))).expect("read"),
        None
    );
}

/// M3: a record the store never wrote is read as broken: a finished without its started, a double finished, a gap.
#[test]
fn history_refuses_a_broken_record_set() {
    let step_record = |host: &MemoryRunRecords, run: &RecordName, phase: &str, position: i64| {
        let mut fields = vec![
            ("run", Given::Reference(run.clone())),
            ("phase", Given::Value(MetadataValue::Text(phase.into()))),
            ("step", Given::Value(MetadataValue::Text("one".into()))),
            ("key", Given::Value(MetadataValue::Text("call".into()))),
            ("position", Given::Value(MetadataValue::Whole(position))),
        ];
        if phase == "finished" {
            fields.push(("end", Given::Value(MetadataValue::Text("continued".into()))));
        }
        block(host.write(vec![Op::Create(NewRecord {
            kind: STEP_KIND,
            fields,
            names: &[],
            parts: Vec::new(),
        })]))
        .expect("written");
    };
    for broken in ["finished-first", "double-finished", "gap"] {
        let host = MemoryRunRecords::default();
        let store = RecordRunStore::new(&host);
        let run = start(&store);
        let name = RecordName::of(run.as_str());
        match broken {
            "finished-first" => step_record(&host, &name, "finished", 1),
            "double-finished" => {
                step_record(&host, &name, "started", 1);
                step_record(&host, &name, "finished", 1);
                step_record(&host, &name, "finished", 1);
            }
            _ => {
                step_record(&host, &name, "started", 1);
                step_record(&host, &name, "started", 3);
            }
        }
        assert!(
            block(store.history(&run)).is_err(),
            "{broken} must be refused"
        );
    }
    // keep the unused names honest: the stamp enum is part of the port the host fills
    let _ = (RUN_KIND, Stamp::Now);
}

/// M3: a write the host refuses changes nothing (all or nothing), and the step is then not recorded.
#[test]
fn a_refused_write_changes_nothing() {
    let host = MemoryRunRecords::default();
    let store = RecordRunStore::new(&host);
    let run = start(&store);
    host.fail_write_from.set(1);
    assert!(block(store.append(&run, started("one"))).is_err());
    host.fail_write_from.set(0);
    let history = block(store.history(&run)).expect("read").expect("a run");
    assert!(history.steps.is_empty(), "no step was recorded");
}

/// The run ends in the SAME write as its last finished record: one write, both or neither; a refused write leaves the run running.
#[test]
fn the_last_finished_record_and_the_end_state_are_one_write() {
    let host = MemoryRunRecords::default();
    let store = RecordRunStore::new(&host);
    let run = start(&store);
    block(store.append(&run, started("one"))).expect("started");
    let before = host.writes();
    host.fail_write_from.set(before + 1);
    assert!(
        block(store.finish(&run, finished("one", StepEnd::Continued), RunState::Done)).is_err()
    );
    host.fail_write_from.set(0);
    let history = block(store.history(&run)).expect("read").expect("a run");
    assert_eq!(history.state, RunState::Running, "neither half was kept");
    assert_eq!(history.steps, vec![started("one")]);
    let before = host.writes();
    block(store.finish(&run, finished("one", StepEnd::Continued), RunState::Done)).expect("finish");
    assert_eq!(host.writes(), before + 1, "one write");
    let history = block(store.history(&run)).expect("read").expect("a run");
    assert_eq!(history.state, RunState::Done);
    assert_eq!(history.steps.len(), 2);
    // an ended run takes nothing more, and a started record never ends a run
    assert!(block(store.append(&run, started("two"))).is_err());
    let other = start(&store);
    assert!(block(store.finish(&other, started("x"), RunState::Done)).is_err());
}

/// Two writers read the same waiting run, both pass the check: the host refuses the one whose expected state is stale, so an ended run
/// never goes back (the state write carries what the caller read).
#[test]
fn a_stale_state_write_is_refused() {
    let host = MemoryRunRecords::default();
    let store = RecordRunStore::new(&host);
    let run = start(&store);
    block(store.move_to(&run, RunState::Waiting)).expect("waiting");
    let name = RecordName::of(run.as_str());
    let text = |t: &str| MetadataValue::Text(t.to_owned());
    // writer A ends the run
    block(store.move_to(&run, RunState::Done)).expect("done");
    // writer B read `waiting` earlier and now writes `running` with that stale expectation
    let stale = block(host.write(vec![Op::PutOwn {
        record: name,
        field: "state",
        expect: text("waiting"),
        value: text("running"),
    }]));
    assert!(stale.is_err(), "a stale expectation is refused");
    let history = block(store.history(&run)).expect("read").expect("a run");
    assert_eq!(
        history.state,
        RunState::Done,
        "an ended run never leaves its end state"
    );
}
