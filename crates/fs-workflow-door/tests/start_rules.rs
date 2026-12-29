//! Rows M3 of the run object: a start about a repository is refused, fail closed and with a named code, when the commit text is bad,
//! the workflow digest is not on the allow list, the subject does not resolve, or an AI seat has no valid consent.

mod support;

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow_client::{RunInput, RunReport};
use fs_workflow_door::{AiSeats, AllowList, Consents, StartAbout, StartGuards, Subjects};
use fs_workflow_run::{Plan, Reading, RecordName, WorkflowDigest, WorkflowSource};
use support::{Connection, Files, ask, connection};

const FLOW: &str = "object.update.direct";
const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

struct Known(Vec<&'static str>);
impl Subjects for Known {
    fn resolves<'a>(&'a self, subject: &'a RecordName) -> Reading<'a, bool> {
        Box::pin(std::future::ready(Ok(self.0.contains(&subject.as_str()))))
    }
}

struct Broken;
impl Subjects for Broken {
    fn resolves<'a>(&'a self, _: &'a RecordName) -> Reading<'a, bool> {
        Box::pin(std::future::ready(Err(Refusal::forbidden("store-down"))))
    }
}

/// The list holds at most one digest.
struct Allowed(Option<WorkflowDigest>);
impl AllowList for Allowed {
    fn allows<'a>(&'a self, _: &'a WorkflowName, digest: &'a WorkflowDigest) -> Reading<'a, bool> {
        Box::pin(std::future::ready(Ok(self.0.as_ref() == Some(digest))))
    }
}

struct Valid(Vec<&'static str>);
impl Consents for Valid {
    fn valid<'a>(&'a self, consent: &'a RecordName) -> Reading<'a, bool> {
        Box::pin(std::future::ready(Ok(self.0.contains(&consent.as_str()))))
    }
}

struct Seats(bool);
impl AiSeats for Seats {
    fn is_ai(&self, _: &fs_rpc::Seat) -> bool {
        self.0
    }
}

fn digest_of_flow() -> WorkflowDigest {
    let name = WorkflowName::parse(FLOW).expect("a name");
    let workflow = futures_executor::block_on(Files.workflow(&name))
        .expect("read")
        .expect("a workflow");
    WorkflowDigest::of(&Plan::read(&workflow).expect("a plan")).expect("a digest")
}

fn about(subject: Option<&str>, consent: Option<&str>, commit: Option<&str>) -> StartAbout {
    StartAbout {
        subject: subject.map(RecordName::of),
        consent: consent.map(RecordName::of),
        commit: commit.map(str::to_owned),
    }
}

/// A start with the given ports; the answer is the word of the refusal, or `done`.
fn start(subjects: &dyn Subjects, allow: &dyn AllowList, ai: bool, said: &StartAbout) -> String {
    let c: Connection = connection(fs_kernel_interfaces::module::Actor::Person, true);
    let consents = Valid(vec!["consent-1"]);
    let seats = Seats(ai);
    let guards = StartGuards {
        subjects,
        allow,
        consents: &consents,
        ai_seats: &seats,
    };
    let runner = c.runner().with_guards(&guards);
    let report =
        futures_executor::block_on(runner.run_about(&ask(FLOW), &RunInput::none(), None, said));
    match report {
        RunReport::Done { code, .. } | RunReport::Refused { code, .. } => code.as_str().to_owned(),
        other => format!("{other:?}"),
    }
}

#[test]
fn a_start_that_passes_every_rule_runs() {
    let allow = Allowed(Some(digest_of_flow()));
    let said = about(Some("repo-1"), None, Some(COMMIT));
    assert_eq!(start(&Known(vec!["repo-1"]), &allow, false, &said), "done");
}

#[test]
fn a_subject_that_does_not_resolve_is_refused() {
    let allow = Allowed(Some(digest_of_flow()));
    let said = about(Some("repo-9"), None, Some(COMMIT));
    assert_eq!(
        start(&Known(vec!["repo-1"]), &allow, false, &said),
        "subject-not-found"
    );
    // no subject named at all is the same refusal
    let said = about(None, None, Some(COMMIT));
    assert_eq!(
        start(&Known(vec!["repo-1"]), &allow, false, &said),
        "subject-not-found"
    );
}

#[test]
fn a_digest_that_is_not_on_the_list_is_refused() {
    let said = about(Some("repo-1"), None, Some(COMMIT));
    assert_eq!(
        start(&Known(vec!["repo-1"]), &Allowed(None), false, &said),
        "digest-not-allowed"
    );
    let other = WorkflowDigest::parse(&"c".repeat(64)).expect("a digest");
    assert_eq!(
        start(&Known(vec!["repo-1"]), &Allowed(Some(other)), false, &said),
        "digest-not-allowed"
    );
}

#[test]
fn an_ai_seat_needs_a_valid_consent() {
    let allow = Allowed(Some(digest_of_flow()));
    let subjects = Known(vec!["repo-1"]);
    let none = about(Some("repo-1"), None, Some(COMMIT));
    assert_eq!(start(&subjects, &allow, true, &none), "consent-missing");
    let made_up = about(Some("repo-1"), Some("consent-9"), Some(COMMIT));
    assert_eq!(start(&subjects, &allow, true, &made_up), "consent-invalid");
    let good = about(Some("repo-1"), Some("consent-1"), Some(COMMIT));
    assert_eq!(start(&subjects, &allow, true, &good), "done");
    // a person needs none, but a consent a person names is still judged
    assert_eq!(start(&subjects, &allow, false, &none), "done");
    assert_eq!(start(&subjects, &allow, false, &made_up), "consent-invalid");
}

#[test]
fn a_bad_commit_text_is_refused() {
    let allow = Allowed(Some(digest_of_flow()));
    for bad in ["main", "0123456", &COMMIT.to_uppercase(), ""] {
        let said = about(Some("repo-1"), None, Some(bad));
        assert_eq!(
            start(&Known(vec!["repo-1"]), &allow, false, &said),
            "bad-commit",
            "{bad:?}"
        );
    }
}

#[test]
fn a_port_that_fails_refuses_the_start() {
    let allow = Allowed(Some(digest_of_flow()));
    let said = about(Some("repo-1"), None, Some(COMMIT));
    assert_eq!(start(&Broken, &allow, false, &said), "forbidden");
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
    assert!(matches!(report, RunReport::Refused { code, .. } if code.as_str() == "no-start-rules"));
}
