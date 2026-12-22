//! One workflow as a row of the list (`rows@1.2.0`).
//!
//! Pattern: Adapter (a `Workflow` as the values by the field names of `catalog/forms.json`).

use fs_kernel_interfaces::module::{RecordView, Value};
use fs_kernel_types::CheckedName as _;
use fs_workflow::Workflow;

use crate::family::Family;
use crate::status::Status;

/// The row of `workflow`: its id is its name; the columns are family, name, status, steps, parts without an object.
pub(crate) fn row(workflow: &Workflow) -> RecordView {
    let mut view = RecordView::default();
    workflow.name().as_str().clone_into(&mut view.id);
    view.values = vec![
        Value::new("family", Family::of(workflow.name()).word()),
        Value::new("status", Status::of(workflow).word()),
        Value::new("title", &workflow.title.text()),
        Value::new("name", workflow.name().as_str()),
        Value::new("stepCount", &workflow.steps().len().to_string()),
        Value::new("foreignCount", &workflow.foreign_count().to_string()),
    ];
    view
}
