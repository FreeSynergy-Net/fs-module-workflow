//! The refusals of a start that is about a repository (M3): fail closed, each with its own code.
//!
//! Pattern: Port + Adapter – what only another module knows is asked through ports ([`Subjects`]: does the repository exist,
//! [`AllowList`]: is this workflow digest allowed at its pin, [`Consents`]: is this guard consent valid for this seat,
//! [`AiSeats`]: is the seat an AI's). A port that fails refuses the start (never "no answer = yes"). The check order is fixed so a caller
//! cannot learn more than its first refusal: the commit text, the digest, the subject, the commit, the consent.
//! The consent is only READ here; it is used up in the same write that begins the run (`RunOrigin::consent_start`, `Op::UseUp`).

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_types::WorkflowName;
use fs_rpc::Seat;
use fs_workflow_run::{CommitId, ConsentStart, Reading, RecordName, RunAbout, WorkflowDigest};

/// Pattern: Port – the repositories of the repository module.
pub trait Subjects {
    /// Whether the repository `subject` exists.
    fn resolves<'a>(&'a self, subject: &'a RecordName) -> Reading<'a, bool>;
}

/// Pattern: Port – the allow list of workflow digests: a workflow may be started only at a digest the list names for it.
pub trait AllowList {
    /// Whether `digest` is on the list for `workflow` (its pin).
    fn allows<'a>(
        &'a self,
        workflow: &'a WorkflowName,
        digest: &'a WorkflowDigest,
    ) -> Reading<'a, bool>;
}

/// Pattern: Port – the guard consents.
pub trait Consents {
    /// Whether `consent` is a valid, unused consent of the guard for exactly this start (seat, workflow, digest, subject, commit): one
    /// granted for another subject, workflow, commit or seat is not. A reading only; the run's first write uses it up.
    fn valid<'a>(&'a self, consent: &'a RecordName, start: &'a ConsentStart) -> Reading<'a, bool>;
}

/// Pattern: Port – which seats are an AI's (a fact the host attests; the door only knows a person and a bot). A host that cannot tell
/// refuses: the answer is a reading that can fail, never a `false` that stands for "unknown".
pub trait AiSeats {
    /// Whether `seat` is the seat of an AI.
    fn is_ai<'a>(&'a self, seat: &'a Seat) -> Reading<'a, bool>;

    /// The host's text of `seat`, the one a consent is granted to; `None` = the host cannot name it (the start is refused).
    fn key_of(&self, seat: &Seat) -> Option<String>;
}

/// The four ports of the start rules, handed in together so no start can be wired with a rule missing.
pub struct StartGuards<'a> {
    /// The repositories.
    pub subjects: &'a dyn Subjects,
    /// The allowed digests.
    pub allow: &'a dyn AllowList,
    /// The guard consents.
    pub consents: &'a dyn Consents,
    /// The AI seats.
    pub ai_seats: &'a dyn AiSeats,
}

/// What the caller says about the run, as text and names, before anything is checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartAbout {
    /// The repository the run is about.
    pub subject: Option<RecordName>,
    /// The guard consent the start is made under.
    pub consent: Option<RecordName>,
    /// The commit the subject is checked at, as typed.
    pub commit: Option<String>,
}

fn forbidden(detail: &'static str) -> Refusal {
    Refusal::forbidden(detail)
}

impl StartGuards<'_> {
    /// Checks a start and returns what the run keeps about itself.
    ///
    /// # Errors
    /// `forbidden` with `bad-commit` (not 40 lower-case hex), `digest-not-allowed`, `subject-not-found` (no subject named, or it does
    /// not resolve), `commit-missing` (a subject without a commit), `seat-unknown`, `consent-missing` (an AI seat named none) or `consent-invalid`. A port that refuses refuses the start with its own
    /// refusal.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    pub async fn check(
        &self,
        seat: &Seat,
        workflow: &WorkflowName,
        digest: &WorkflowDigest,
        about: &StartAbout,
    ) -> Result<RunAbout, Refusal> {
        let commit = match &about.commit {
            None => None,
            Some(text) => Some(CommitId::parse(text).ok_or_else(|| forbidden("bad-commit"))?),
        };
        // a start that names a repository names the commit it checks (no exempt workflow)
        if about.subject.is_some() && commit.is_none() {
            return Err(forbidden("commit-missing"));
        }
        if !self.allow.allows(workflow, digest).await? {
            return Err(forbidden("digest-not-allowed"));
        }
        let subject = about
            .subject
            .as_ref()
            .ok_or_else(|| forbidden("subject-not-found"))?;
        if !self.subjects.resolves(subject).await? {
            return Err(forbidden("subject-not-found"));
        }
        // a host that cannot tell whether the seat is an AI's, or cannot name it, refuses the start
        let seat_key = self
            .ai_seats
            .key_of(seat)
            .ok_or_else(|| forbidden("seat-unknown"))?;
        if self.ai_seats.is_ai(seat).await? && about.consent.is_none() {
            return Err(forbidden("consent-missing"));
        }
        // a consent that is named is judged for every seat: a made-up reference never rides along
        if let Some(consent) = &about.consent {
            let start = ConsentStart {
                seat: Some(seat_key.clone()),
                workflow: workflow.clone(),
                digest: digest.clone(),
                subject: Some(subject.clone()),
                commit: commit.clone(),
            };
            if !self.consents.valid(consent, &start).await? {
                return Err(forbidden("consent-invalid"));
            }
        }
        Ok(RunAbout {
            subject: Some(subject.clone()),
            consent: about.consent.clone(),
            commit,
            seat: Some(seat_key),
            digest: Some(digest.clone()),
        })
    }
}
