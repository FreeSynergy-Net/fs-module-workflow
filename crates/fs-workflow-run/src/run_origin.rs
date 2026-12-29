//! Pattern: Value Object – what a run was started FROM: the workflow as it was (its digest, made by the runner), the permit profile it
//! was started under, and what the run is about (the subject record, the consent that let an AI seat start, the commit the subject is
//! checked at). Every part is parsed once at the edge; the store keeps them and the header fields are read only.

use fs_kernel_interfaces::object::ProfileRef;

use crate::{RecordName, WorkflowDigest};

/// A full commit id: exactly 40 lower-case hex characters. Anything else (a short id, a branch name, upper case) is refused, so a run
/// names the one commit it checked and never a moving word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitId(String);

impl CommitId {
    /// A commit id from text: 40 lower-case hex characters, else `None`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        (text.len() == 40
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        .then(|| Self(text.to_owned()))
    }

    /// The hex text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a run was started FROM. The store keeps all of it so a resume can refuse a changed workflow (H8), re-read the profile as it is
/// now (H11) and show what the run was about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunOrigin {
    digest: WorkflowDigest,
    profile: ProfileRef,
    subject: Option<RecordName>,
    consent: Option<RecordName>,
    commit: Option<CommitId>,
}

impl RunOrigin {
    /// The origin of a run of `digest` under `profile`, about nothing in particular.
    #[must_use]
    pub fn new(digest: WorkflowDigest, profile: ProfileRef) -> Self {
        Self {
            digest,
            profile,
            subject: None,
            consent: None,
            commit: None,
        }
    }

    /// The same origin about the repository `subject`.
    #[must_use]
    pub fn about(mut self, subject: RecordName) -> Self {
        self.subject = Some(subject);
        self
    }

    /// The same origin started under the guard consent `consent`.
    #[must_use]
    pub fn consented(mut self, consent: RecordName) -> Self {
        self.consent = Some(consent);
        self
    }

    /// The same origin for the subject as it was at `commit`.
    #[must_use]
    pub fn at_commit(mut self, commit: CommitId) -> Self {
        self.commit = Some(commit);
        self
    }

    /// The workflow digest.
    #[must_use]
    pub fn digest(&self) -> &WorkflowDigest {
        &self.digest
    }

    /// The profile it was started under.
    #[must_use]
    pub fn profile(&self) -> &ProfileRef {
        &self.profile
    }

    /// The repository the run is about.
    #[must_use]
    pub fn subject(&self) -> Option<&RecordName> {
        self.subject.as_ref()
    }

    /// The guard consent the run was started under.
    #[must_use]
    pub fn consent(&self) -> Option<&RecordName> {
        self.consent.as_ref()
    }

    /// The commit the subject was checked at.
    #[must_use]
    pub fn commit(&self) -> Option<&CommitId> {
        self.commit.as_ref()
    }
}

/// What a start says about the run, checked at the edge: the subject, the consent and the commit. The runner copies it into the origin of
/// the run it keeps (when it keeps one).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunAbout {
    /// The repository the run is about.
    pub subject: Option<RecordName>,
    /// The guard consent the run is started under.
    pub consent: Option<RecordName>,
    /// The commit the subject is checked at.
    pub commit: Option<CommitId>,
}

impl RunOrigin {
    /// The same origin with what the start said (a part the start did not name stays as it was).
    #[must_use]
    pub fn with_about(mut self, about: &RunAbout) -> Self {
        if let Some(subject) = &about.subject {
            self.subject = Some(subject.clone());
        }
        if let Some(consent) = &about.consent {
            self.consent = Some(consent.clone());
        }
        if let Some(commit) = &about.commit {
            self.commit = Some(commit.clone());
        }
        self
    }
}
