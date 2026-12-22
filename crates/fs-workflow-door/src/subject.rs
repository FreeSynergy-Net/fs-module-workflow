//! What the run is about: the client's typed input, turned once into the runner's subject at the edge.
//!
//! Pattern: Adapter – the runner's `Subject` carries a record and text fields; a value becomes its text, a reference to an object
//! becomes the field of that name holding the id. (A typed subject is a card: a secret-typed value must be refused here, see
//! `tests/pending.rs` of the client crate.)

use std::fmt::Write as _;

use fs_kernel_types::CheckedName as _;
use fs_workflow_client::{FieldValue, RunInput};
use fs_workflow_run::Subject;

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
