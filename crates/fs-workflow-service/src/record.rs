//! One workflow as a whole (`single-record@1.3.0`).
//!
//! Pattern: Adapter (a `Workflow` as the values by the field names of `catalog/forms.json`). The comment block of the file
//! (the rules text of the flow) is the content; the old names and the counts are fields.

use fs_kernel_interfaces::module::{RecordView, Value};
use fs_kernel_types::{BasicValue as _, CheckedName as _};
use fs_workflow::Workflow;

use crate::rows::row;

/// The record of `workflow`.
pub(crate) fn record(workflow: &Workflow) -> RecordView {
    let mut view = row(workflow);
    if let Some(summary) = &workflow.summary {
        view.values.push(Value::new("summary", &summary.text()));
    }
    let comment = workflow
        .foreign
        .iter()
        .filter(|part| part.reason().as_str() == "comment")
        .map(|part| part.source().canonical())
        .collect::<Vec<_>>()
        .join("\n");
    if !comment.is_empty() {
        view.values.push(Value::new("content", &comment));
    }
    for alias in &workflow.aliases {
        view.values.push(Value::new("aliases", alias.as_str()));
    }
    view
}
