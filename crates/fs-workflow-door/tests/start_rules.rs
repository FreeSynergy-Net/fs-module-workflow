//! Rows M3 of the run object: a start about a repository is refused, fail closed and with a named code, when the commit text is bad or
//! missing, the workflow digest is not on the allow list, the subject does not resolve, the host cannot tell the seat, or an AI seat has
//! no valid consent. The consent rows (a consent for another start) are in `start_consent.rs`.

mod support;

use fs_workflow_client::{RunInput, RunReport};
use fs_workflow_door::{AiSeats, AllowList, Consents, StartAbout, StartGuards, Subjects};
use fs_workflow_run::{RecordName, WorkflowDigest};
use support::ports::{
    Allowed, Broken, COMMIT, FLOW, Granted, Known, Seats, digest_of_flow, start_of,
};
use support::{Connection, ask, connection};

pub fn about(subject: Option<&str>, consent: Option<&str>, commit: Option<&str>) -> StartAbout {
    StartAbout {
        subject: subject.map(RecordName::of),
        consent: consent.map(RecordName::of),
        commit: commit.map(str::to_owned),
    }
}

/// A start with the given ports; the answer is the word of the refusal, or `done`.
fn start(
    subjects: &dyn Subjects,
    allow: &dyn AllowList,
    consents: &dyn Consents,
    seats: &dyn AiSeats,
    said: &StartAbout,
) -> String {
    let c: Connection = connection(fs_kernel_interfaces::module::Actor::Person, true);
    let guards = StartGuards {
        subjects,
        allow,
        consents,
        ai_seats: seats,
    };
    let store = fs_workflow_run::kit::MemoryRunStore::default();
    store.grant("consent-1", start_of("repo-1", COMMIT));
    let runner = c.runner().with_guards(&guards).with_store(&store);
    let report =
        futures_executor::block_on(runner.run_about(&ask(FLOW), &RunInput::none(), None, said));
    match report {
        RunReport::Done { code, .. } | RunReport::Refused { code, .. } => {
            fs_kernel_types::CheckedName::as_str(&code).to_owned()
        }
        other => format!("{other:?}"),
    }
}

fn ok_start(
    subjects: &dyn Subjects,
    allow: &dyn AllowList,
    seats: Seats,
    said: &StartAbout,
) -> String {
    let consents = Granted(vec![("consent-1", start_of("repo-1", COMMIT))]);
    start(subjects, allow, &consents, &seats, said)
}

#[test]
fn a_start_that_passes_every_rule_runs() {
    let allow = Allowed(Some(digest_of_flow()));
    let said = about(Some("repo-1"), None, Some(COMMIT));
    let known = Known(vec!["repo-1"]);
    assert_eq!(ok_start(&known, &allow, Seats::NotAi, &said), "done");
}

#[test]
fn a_subject_that_does_not_resolve_is_refused() {
    let allow = Allowed(Some(digest_of_flow()));
    let known = Known(vec!["repo-1"]);
    let said = about(Some("repo-9"), None, Some(COMMIT));
    assert_eq!(
        ok_start(&known, &allow, Seats::NotAi, &said),
        "subject-not-found"
    );
    // no subject named at all is the same refusal
    let said = about(None, None, Some(COMMIT));
    assert_eq!(
        ok_start(&known, &allow, Seats::NotAi, &said),
        "subject-not-found"
    );
}

#[test]
fn a_digest_that_is_not_on_the_list_is_refused() {
    let said = about(Some("repo-1"), None, Some(COMMIT));
    let known = Known(vec!["repo-1"]);
    let refused = ok_start(&known, &Allowed(None), Seats::NotAi, &said);
    assert_eq!(refused, "digest-not-allowed");
    let other = WorkflowDigest::parse(&"c".repeat(64)).expect("a digest");
    let refused = ok_start(&known, &Allowed(Some(other)), Seats::NotAi, &said);
    assert_eq!(refused, "digest-not-allowed");
}

#[test]
fn an_ai_seat_needs_a_valid_consent() {
    let allow = Allowed(Some(digest_of_flow()));
    let known = Known(vec!["repo-1"]);
    let none = about(Some("repo-1"), None, Some(COMMIT));
    assert_eq!(
        ok_start(&known, &allow, Seats::Ai, &none),
        "consent-missing"
    );
    let made_up = about(Some("repo-1"), Some("consent-9"), Some(COMMIT));
    assert_eq!(
        ok_start(&known, &allow, Seats::Ai, &made_up),
        "consent-invalid"
    );
    let good = about(Some("repo-1"), Some("consent-1"), Some(COMMIT));
    assert_eq!(ok_start(&known, &allow, Seats::Ai, &good), "done");
    // a person needs none, but a consent a person names is still judged
    assert_eq!(ok_start(&known, &allow, Seats::NotAi, &none), "done");
    assert_eq!(
        ok_start(&known, &allow, Seats::NotAi, &made_up),
        "consent-invalid"
    );
}

#[test]
fn a_host_that_cannot_tell_the_seat_refuses_the_start() {
    let allow = Allowed(Some(digest_of_flow()));
    let known = Known(vec!["repo-1"]);
    let none = about(Some("repo-1"), None, Some(COMMIT));
    // "cannot tell" is a refusal, never "not an AI": an AI never starts without a consent that way
    assert_eq!(
        ok_start(&known, &allow, Seats::CannotTell, &none),
        "forbidden"
    );
    assert_eq!(
        ok_start(&known, &allow, Seats::NoName, &none),
        "seat-unknown"
    );
}

#[test]
fn a_bad_commit_text_is_refused() {
    let allow = Allowed(Some(digest_of_flow()));
    let known = Known(vec!["repo-1"]);
    for bad in ["main", "0123456", &COMMIT.to_uppercase(), ""] {
        let said = about(Some("repo-1"), None, Some(bad));
        assert_eq!(
            ok_start(&known, &allow, Seats::NotAi, &said),
            "bad-commit",
            "{bad:?}"
        );
    }
}

#[test]
fn a_subject_without_a_commit_is_refused() {
    let allow = Allowed(Some(digest_of_flow()));
    let said = about(Some("repo-1"), None, None);
    let refused = ok_start(&Known(vec!["repo-1"]), &allow, Seats::NotAi, &said);
    assert_eq!(refused, "commit-missing");
}

#[test]
fn a_port_that_fails_refuses_the_start() {
    let allow = Allowed(Some(digest_of_flow()));
    let said = about(Some("repo-1"), None, Some(COMMIT));
    assert_eq!(ok_start(&Broken, &allow, Seats::NotAi, &said), "forbidden");
}

#[test]
fn a_runner_without_start_rules_refuses_a_start_about_a_repository() {
    let c = connection(fs_kernel_interfaces::module::Actor::Person, true);
    let said = about(Some("repo-1"), None, Some(COMMIT));
    let report = futures_executor::block_on(c.runner().run_about(
        &ask(FLOW),
        &RunInput::none(),
        None,
        &said,
    ));
    assert!(
        matches!(report, RunReport::Refused { code, .. } if fs_kernel_types::CheckedName::as_str(&code) == "no-start-rules")
    );
}
