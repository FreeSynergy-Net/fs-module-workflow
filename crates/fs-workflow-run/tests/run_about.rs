//! The runner copies what a start said (subject, consent, commit) into the origin of the run it keeps.

mod support;

use std::rc::Rc;

use fs_workflow_run::kit::MemoryRunStore;
use fs_workflow_run::{
    CommitId, ConsentStart, Plan, RESULT_FIELD_BYTES, RESULT_FIELDS, RESULT_RUN_BYTES, RecordName,
    RunAbout, RunOutcome, RunState, WorkflowDigest,
};
use support::{Setup, parsed};

const COUNTERS: [(&str, u64); 3] = [
    (RESULT_FIELDS, 4),
    (RESULT_FIELD_BYTES, 64),
    (RESULT_RUN_BYTES, 256),
];

const ONE: &str = "  - one:\n      call: act:1.0.0@rec\n";

#[test]
fn the_kept_run_names_its_subject_consent_and_commit() {
    let store = Rc::new(MemoryRunStore::default());
    let plan = Plan::read(&parsed(ONE)).expect("a plan");
    let digest = WorkflowDigest::of(&plan).expect("a digest");
    let about = RunAbout {
        subject: Some(RecordName::of("repo-1")),
        consent: Some(RecordName::of("consent-1")),
        commit: CommitId::parse(&"b".repeat(40)),
        seat: Some("seat-1".into()),
        digest: Some(digest.clone()),
    };
    // the guard granted the consent for exactly this start; the run uses it up as it begins
    store.grant(
        "consent-1",
        ConsentStart {
            seat: about.seat.clone(),
            workflow: plan.name.clone(),
            digest,
            subject: about.subject.clone(),
            commit: about.commit.clone(),
        },
    );
    let (outcome, _) = Setup::new(ONE, &COUNTERS)
        .store(store.clone())
        .about(about.clone())
        .run();
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    let history = store.get(&store.first().expect("a run")).expect("history");
    assert_eq!(history.state, RunState::Done);
    assert_eq!(history.origin.subject(), about.subject.as_ref());
    assert_eq!(history.origin.consent(), about.consent.as_ref());
    assert_eq!(history.origin.commit(), about.commit.as_ref());
}

#[test]
fn a_run_without_a_start_about_it_names_nothing() {
    let store = Rc::new(MemoryRunStore::default());
    let (outcome, _) = Setup::new(ONE, &COUNTERS).store(store.clone()).run();
    assert!(matches!(outcome, RunOutcome::Finished), "{outcome:?}");
    let history = store.get(&store.first().expect("a run")).expect("history");
    assert!(history.origin.subject().is_none() && history.origin.commit().is_none());
}

/// M2: the start checked one digest; when the plan the runner loads has another, the run is refused and nothing runs or is kept.
#[test]
fn a_plan_that_is_not_the_checked_one_is_refused_and_nothing_runs() {
    let store = Rc::new(MemoryRunStore::default());
    let about = RunAbout {
        digest: fs_workflow_run::WorkflowDigest::parse(&"d".repeat(64)),
        ..RunAbout::default()
    };
    let ((outcome, _), sent) = Setup::new(ONE, &COUNTERS)
        .store(store.clone())
        .about(about)
        .run_sent();
    assert!(
        matches!(&outcome, RunOutcome::Refused { why, .. } if why.detail() == "workflow-changed"),
        "{outcome:?}"
    );
    assert!(sent.is_empty(), "no command was sent");
    assert!(store.first().is_none(), "no run was kept");
}
