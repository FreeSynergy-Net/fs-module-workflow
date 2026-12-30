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

/// The subject the steps of a run checked for the repository `checked` act on: the input may name that repository or none, never another
/// (`subject-mismatch`; a reference field of that name cannot be tied to the checked record and is refused too), and the steps are fed the
/// checked name, whatever the input said.
///
/// # Errors
/// `forbidden` `subject-mismatch`.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn subject_checked(input: &RunInput, checked: &RecordName) -> Result<Subject, Refusal> {
    let mismatch = || Refusal::forbidden("subject-mismatch");
    for (name, value) in input.fields() {
        if name.as_str() == SUBJECT_FIELD
            && !matches!(value, FieldValue::Text(t) if t == checked.as_str())
        {
            return Err(mismatch());
        }
    }
    if input
        .refs()
        .iter()
        .any(|(name, _)| name.as_str() == SUBJECT_FIELD)
    {
        return Err(mismatch());
    }
    Ok(subject_of(input).with_field(SUBJECT_FIELD, checked.as_str()))
}
