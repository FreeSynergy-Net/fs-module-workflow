//! What the run is about: the client's typed input, turned once into the runner's subject at the edge.
//!
//! Pattern: Adapter – the runner's `Subject` carries a record and text fields; a value becomes its text, a reference to an object
//! becomes the field of that name holding the id. (A typed subject is a card: a secret-typed value must be refused here, see
//! `tests/pending.rs` of the client crate.)

use std::fmt::Write as _;

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_types::CheckedName as _;
use fs_workflow_client::{FieldValue, RunInput};
use fs_workflow_run::{RecordName, Subject};

/// The field of the input that may name the repository a run is about.
pub const SUBJECT_FIELD: &str = "subject";

/// The subject of `input`.
#[must_use]
pub fn subject_of(input: &RunInput) -> Subject {
    let mut subject = Subject::none();
    for (name, value) in input.fields() {
        let text = match value {
            FieldValue::Text(t) => t.clone(),
            FieldValue::Whole(n) => n.to_string(),
            FieldValue::Flag(b) => b.to_string(),
            _ => continue,
        };
        subject = subject.with_field(name.as_str(), &text);
    }
    for (name, id) in input.refs() {
        let hex = id.0.iter().fold(String::new(), |mut text, b| {
            let _ = write!(text, "{b:02x}");
            text
        });
        subject = subject.with_field(name.as_str(), &hex);
    }
    subject
}

/// The field of the input that may name the commit.
pub const COMMIT_FIELD: &str = "commit";
/// A second name the input may call the repository by.
pub const REPOSITORY_FIELD: &str = "repository";

/// The subject the steps of a run checked for the repository `checked` at `commit` act on: the input may name that repository (as
/// `subject` or `repository`) and that commit (as `commit`) or nothing, never another (`subject-mismatch`; a reference field of one of
/// those names cannot be tied to the checked record and is refused too), and the steps are fed the checked values, whatever the input said.
///
/// # Errors
/// `forbidden` `subject-mismatch`.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn subject_checked(
    input: &RunInput,
    checked: &RecordName,
    commit: Option<&str>,
) -> Result<Subject, Refusal> {
    let mismatch = || Refusal::forbidden("subject-mismatch");
    let wanted = |field: &str| match field {
        SUBJECT_FIELD | REPOSITORY_FIELD => Some(Some(checked.as_str())),
        COMMIT_FIELD => Some(commit),
        _ => None,
    };
    for (name, value) in input.fields() {
        if let Some(want) = wanted(name.as_str())
            && !matches!((value, want), (FieldValue::Text(t), Some(w)) if t == w)
        {
            return Err(mismatch());
        }
    }
    if input
        .refs()
        .iter()
        .any(|(name, _)| wanted(name.as_str()).is_some())
    {
        return Err(mismatch());
    }
    let mut subject = subject_of(input)
        .with_field(SUBJECT_FIELD, checked.as_str())
        .with_field(REPOSITORY_FIELD, checked.as_str());
    if let Some(commit) = commit {
        subject = subject.with_field(COMMIT_FIELD, commit);
    }
    Ok(subject)
}
