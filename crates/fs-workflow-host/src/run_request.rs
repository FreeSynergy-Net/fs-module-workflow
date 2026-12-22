//! Pattern: Value Object (parse, don't validate) – what a `workflow.run` command asks for, checked ONCE at the edge: the workflow
//! name and the typed subject the run is about. Nothing here holds a right: the run goes out on a link and the door judges it.

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::Command;
use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow_run::{RecordRef, Subject};

/// The argument that names the workflow to run.
const NAME: &str = "name";
/// The prefix of an argument that carries one field of the subject (`field.title`).
const FIELD: &str = "field.";

/// What one `workflow.run` asks: which workflow, about what.
#[derive(Debug)]
#[must_use]
pub struct RunRequest {
    name: WorkflowName,
    subject: Subject,
}

fn bad(detail: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, detail)
}

impl RunRequest {
    /// Reads the arguments of a `workflow.run` command: `name` (exactly once), the record the command names (the subject's record,
    /// optional) and any number of `field.<name>` values (each name once). Anything else is refused, never ignored.
    ///
    /// # Errors
    /// `bad-arguments`: no or a second `name`, a name that is not a workflow name, a record reference that is not one, a field
    /// without a name or given twice, an argument of another shape.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    pub fn read(command: &Command) -> Result<Self, Refusal> {
        let mut name = None;
        let mut fields: Vec<(&str, &str)> = Vec::new();
        for value in &command.what.args {
            if value.path == NAME {
                if name.replace(value.text.as_str()).is_some() {
                    return Err(bad("run-name-twice"));
                }
            } else if let Some(field) = value.path.strip_prefix(FIELD) {
                if field.is_empty() || fields.iter().any(|(seen, _)| *seen == field) {
                    return Err(bad("run-field-name"));
                }
                fields.push((field, value.text.as_str()));
            } else {
                return Err(bad("run-argument-unknown"));
            }
        }
        let name = name
            .ok_or_else(|| bad("run-name-missing"))
            .and_then(|text| WorkflowName::parse(text).map_err(|_| bad("run-name-invalid")))?;
        let mut subject = match command.what.record.as_deref() {
            Some(id) => Subject::of(RecordRef::parse(id)?),
            None => Subject::none(),
        };
        for (field, text) in fields {
            subject = subject.with_field(field, text);
        }
        Ok(Self { name, subject })
    }

    /// The workflow to run.
    #[must_use]
    pub fn name(&self) -> &WorkflowName {
        &self.name
    }

    /// What the run is about.
    #[must_use]
    pub fn into_subject(self) -> Subject {
        self.subject
    }
}
