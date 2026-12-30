//! Rows M1 of the run object: a guard consent is granted for exactly one start (seat, workflow, digest, subject, commit) and is USED UP in
//! the same write that begins the run: a consent for another start is refused and begins nothing, and a second start with the same
//! consent is refused. Both stores judge alike.

use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow_run::kit::{MemoryRunRecords, MemoryRunStore};
use fs_workflow_run::{
    CommitId, ConsentStart, RecordName, RecordRunStore, RunAbout, RunOrigin, RunStore,
    WorkflowDigest,
};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn block<T>(future: impl std::future::Future<Output = T>) -> T {
    futures_executor::block_on(future)
}

fn name() -> WorkflowName {
    WorkflowName::parse("kit.flow").expect("a name")
}

fn digest() -> WorkflowDigest {
    WorkflowDigest::parse(&"a".repeat(64)).expect("a digest")
}

fn granted_for(subject: &str, commit: &str) -> ConsentStart {
    ConsentStart {
        seat: Some("seat-1".into()),
        workflow: name(),
        digest: digest(),
        subject: Some(RecordName::of(subject)),
        commit: CommitId::parse(commit),
    }
}

/// The origin of a start of the seat `seat` about `subject` at `commit`, under the consent `consent-1`.
fn origin(seat: &str, subject: &str, commit: &str) -> RunOrigin {
    let about = RunAbout {
        subject: Some(RecordName::of(subject)),
        consent: Some(RecordName::of("consent-1")),
        commit: CommitId::parse(commit),
        seat: Some(seat.into()),
        digest: None,
    };
    RunOrigin::new(
        digest(),
        ProfileRef::named("run.profile").expect("a profile"),
    )
    .with_about(&about)
}

fn rows(store: &impl RunStore, grant: &dyn Fn(&str, ConsentStart)) {
    grant("consent-1", granted_for("repo-1", COMMIT));
    // granted for another subject, commit or seat: refused
    let other_commit = "b".repeat(40);
    assert!(block(store.begin(&name(), origin("seat-1", "repo-2", COMMIT))).is_err());
    assert!(block(store.begin(&name(), origin("seat-1", "repo-1", &other_commit))).is_err());
    assert!(block(store.begin(&name(), origin("seat-2", "repo-1", COMMIT))).is_err());
    // another workflow: refused
    let flow = WorkflowName::parse("kit.other").expect("a name");
    assert!(block(store.begin(&flow, origin("seat-1", "repo-1", COMMIT))).is_err());
    // an unknown consent: refused
    let about = RunAbout {
        consent: Some(RecordName::of("consent-9")),
        ..RunAbout::default()
    };
    let unknown = origin("seat-1", "repo-1", COMMIT).with_about(&about);
    assert!(block(store.begin(&name(), unknown)).is_err());
    // the refusals did not use it up: the right start begins
    let run = block(store.begin(&name(), origin("seat-1", "repo-1", COMMIT))).expect("a run");
    assert!(block(store.history(&run)).expect("history").is_some());
    // a second start with the same consent is refused (single use)
    assert!(block(store.begin(&name(), origin("seat-1", "repo-1", COMMIT))).is_err());
}

#[test]
fn the_fake_store_uses_a_consent_up_with_the_begin() {
    let store = MemoryRunStore::default();
    rows(&store, &|name, start| store.grant(name, start));
}

#[test]
fn the_record_store_uses_a_consent_up_in_the_write_that_begins_the_run() {
    let host = MemoryRunRecords::default();
    let store = RecordRunStore::new(&host);
    rows(&store, &|name, start| host.grant(name, start));
    // the refused starts left no run record behind: exactly the one run
    assert_eq!(host.all().len(), 1);
}
