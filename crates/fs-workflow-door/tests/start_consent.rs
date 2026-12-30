//! Rows M1, M2 and M4 of the run object at the door: a consent holds for exactly one start; the plan that runs is the plan that was
//! checked; the steps act on the checked repository and no other.

mod support;

use std::cell::Cell;

use fs_kernel_types::CheckedName as _;

use fs_workflow_client::{FieldValue, RunInput, RunReport};
use fs_workflow_door::{StartAbout, StartGuards};
use fs_workflow_run::RecordName;
use fs_workflow_run::kit::MemoryRunStore;
use support::ports::{
    Allowed, COMMIT, Changing, FLOW, Granted, Known, SEAT, Seats, digest_of_flow, start_of,
};
use support::{ask, connection};

const OTHER_COMMIT: &str = "fedcba9876543210fedcba9876543210fedcba98";

fn said(subject: &str, commit: &str) -> StartAbout {
    StartAbout {
        subject: Some(RecordName::of(subject)),
        consent: Some(RecordName::of("consent-1")),
        commit: Some(commit.to_owned()),
    }
}

fn word(text: &str) -> fs_kernel_types::CommandWord {
    fs_kernel_types::CommandWord::parse(text).expect("a word")
}

fn code(report: &RunReport) -> String {
    match report {
        RunReport::Done { code, .. } | RunReport::Refused { code, .. } => {
            fs_kernel_types::CheckedName::as_str(code).to_owned()
        }
        other => format!("{other:?}"),
    }
}

/// An AI seat starts about `said` with a consent granted for `granted`, over `input`.
fn ai_start(granted: fs_workflow_run::ConsentStart, said: &StartAbout, input: &RunInput) -> String {
    let store = MemoryRunStore::default();
    store.grant("consent-1", granted.clone());
    ai_start_over(&store, granted, said, input)
}

fn ai_start_over(
    store: &MemoryRunStore,
    granted: fs_workflow_run::ConsentStart,
    said: &StartAbout,
    input: &RunInput,
) -> String {
    let c = connection(fs_kernel_interfaces::module::Actor::Person, true);
    let known = Known(vec!["repo-1", "repo-2"]);
    let allow = Allowed(Some(digest_of_flow()));
    let consents = Granted(vec![("consent-1", granted)]);
    let guards = StartGuards {
        subjects: &known,
        allow: &allow,
        consents: &consents,
        ai_seats: &Seats::Ai,
    };
    let runner = c.runner().with_guards(&guards).with_store(store);
    code(&futures_executor::block_on(runner.run_about(
        &ask(FLOW),
        input,
        None,
        said,
    )))
}

#[test]
fn a_consent_granted_for_the_same_start_is_accepted() {
    let granted = start_of("repo-1", COMMIT);
    assert_eq!(
        ai_start(granted, &said("repo-1", COMMIT), &RunInput::none()),
        "done"
    );
}

#[test]
fn a_consent_granted_for_another_subject_commit_workflow_or_seat_is_refused() {
    let input = RunInput::none();
    // another subject
    let other_subject = start_of("repo-2", COMMIT);
    assert_eq!(
        ai_start(other_subject, &said("repo-1", COMMIT), &input),
        "consent-invalid"
    );
    // another commit
    let other_commit = start_of("repo-1", OTHER_COMMIT);
    assert_eq!(
        ai_start(other_commit, &said("repo-1", COMMIT), &input),
        "consent-invalid"
    );
    // another workflow
    let mut other_workflow = start_of("repo-1", COMMIT);
    other_workflow.workflow =
        fs_kernel_types::WorkflowName::parse("object.create.direct").expect("a name");
    assert_eq!(
        ai_start(other_workflow, &said("repo-1", COMMIT), &input),
        "consent-invalid"
    );
    // another seat
    let mut other_seat = start_of("repo-1", COMMIT);
    other_seat.seat = Some(format!("not-{SEAT}"));
    assert_eq!(
        ai_start(other_seat, &said("repo-1", COMMIT), &input),
        "consent-invalid"
    );
}

#[test]
fn the_source_changing_between_the_check_and_the_run_refuses_and_nothing_runs() {
    let c = connection(fs_kernel_interfaces::module::Actor::Person, true);
    let known = Known(vec!["repo-1"]);
    let allow = Allowed(Some(digest_of_flow()));
    let consents = Granted(vec![("consent-1", start_of("repo-1", COMMIT))]);
    let guards = StartGuards {
        subjects: &known,
        allow: &allow,
        consents: &consents,
        ai_seats: &Seats::Ai,
    };
    // the first two reads (the check, the start) see the workflow as it was; the run's own read sees another one
    let source = Changing {
        from_read: 3,
        reads: Cell::new(0),
    };
    let store = MemoryRunStore::default();
    let runner = c
        .runner_over(&source)
        .with_guards(&guards)
        .with_store(&store);
    let report = futures_executor::block_on(runner.run_about(
        &ask(FLOW),
        &RunInput::none(),
        None,
        &said("repo-1", COMMIT),
    ));
    assert_eq!(code(&report), "workflow-changed");
    assert_eq!(
        source.reads.get(),
        3,
        "the run read the plan a third time and stopped there"
    );
}

#[test]
fn an_input_that_names_another_repository_is_refused() {
    let granted = start_of("repo-1", COMMIT);
    let about = said("repo-1", COMMIT);
    let named = |repo: &str| {
        RunInput::none().with_field(word("subject"), FieldValue::Text(repo.to_owned()))
    };
    assert_eq!(
        ai_start(granted.clone(), &about, &named("repo-2")),
        "subject-mismatch"
    );
    // the checked repository itself is fine
    assert_eq!(ai_start(granted, &about, &named("repo-1")), "done");
}

/// M5: a consent is used up through the door path too: the second start with the same consent is refused.
#[test]
fn a_consent_starts_one_run_through_the_door() {
    let store = MemoryRunStore::default();
    let granted = start_of("repo-1", COMMIT);
    store.grant("consent-1", granted.clone());
    let about = said("repo-1", COMMIT);
    let input = RunInput::none();
    assert_eq!(
        ai_start_over(&store, granted.clone(), &about, &input),
        "done"
    );
    assert_eq!(
        ai_start_over(&store, granted, &about, &input),
        "consent-used"
    );
}

/// M5: without a store that can use a consent up, a start that names one is refused (fail closed).
#[test]
fn a_runner_without_a_store_refuses_a_named_consent() {
    let c = connection(fs_kernel_interfaces::module::Actor::Person, true);
    let (known, allow) = (Known(vec!["repo-1"]), Allowed(Some(digest_of_flow())));
    let consents = Granted(vec![("consent-1", start_of("repo-1", COMMIT))]);
    let guards = StartGuards {
        subjects: &known,
        allow: &allow,
        consents: &consents,
        ai_seats: &Seats::Ai,
    };
    let runner = c.runner().with_guards(&guards);
    let report = futures_executor::block_on(runner.run_about(
        &ask(FLOW),
        &RunInput::none(),
        None,
        &said("repo-1", COMMIT),
    ));
    assert_eq!(code(&report), "consent-not-kept");
}

/// K3: input fields that name the repository or the commit by another name reach the steps only as the checked values.
#[test]
fn an_input_naming_another_repository_or_commit_is_refused() {
    let granted = start_of("repo-1", COMMIT);
    let about = said("repo-1", COMMIT);
    let text = |field: &str, v: &str| {
        RunInput::none().with_field(word(field), FieldValue::Text(v.to_owned()))
    };
    for (field, bad) in [("repository", "repo-2"), ("commit", OTHER_COMMIT)] {
        let refused = ai_start(granted.clone(), &about, &text(field, bad));
        assert_eq!(refused, "subject-mismatch", "{field}");
    }
    assert_eq!(
        ai_start(granted.clone(), &about, &text("commit", COMMIT)),
        "done"
    );
    assert_eq!(
        ai_start(granted, &about, &text("repository", "repo-1")),
        "done"
    );
}
