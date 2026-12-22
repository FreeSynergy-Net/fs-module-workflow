//! The steps of one workflow as cards in columns (`cards-in-columns@1.4.0`), one column each for person, AI, machine and other.
//!
//! Pattern: Adapter (a `Step` as the values by the field names of `catalog/forms.json`). Read only: the card carries no
//! move, create or remove. The order of a card is its position in the file; the raw parts that have no object (nested tasks,
//! expressions) are shown as text after the summary.

use fs_kernel_interfaces::module::{RecordView, Value};
use fs_kernel_types::{BasicValue as _, CheckedName as _};
use fs_workflow::{Step, Workflow};

use crate::column::Column;

/// The id of the card: workflow and step, so one id names one card across workflows.
pub(crate) fn card_id(workflow: &Workflow, step: &Step) -> String {
    format!("{}/{}", workflow.name().as_str(), step.id().as_str())
}

/// The description of a card: the summary, then the parts without an object as the file wrote them.
fn description(step: &Step) -> String {
    let mut text = step
        .summary
        .as_ref()
        .map(fs_workflow::Shown::text)
        .unwrap_or_default();
    for part in &step.foreign {
        if !text.is_empty() {
            text.push_str("\n---\n");
        }
        text.push_str(&part.source().canonical());
    }
    text
}

/// The card of `step`.
pub(crate) fn card(workflow: &Workflow, step: &Step) -> RecordView {
    let column = Column::of(step);
    let mut view = RecordView::default();
    view.id = card_id(workflow, step);
    view.values = vec![
        Value::new("column", column.key()),
        Value::new("columnLabel", column.label()),
        Value::new("workflow", workflow.name().as_str()),
        Value::new("step", step.id().as_str()),
        Value::new("position", &step.position().to_string()),
    ];
    let text = description(step);
    if !text.is_empty() {
        view.values.push(Value::new("description", &text));
    }
    let facts = [
        ("kindWord", step.kind_word.as_ref().map(ToString::to_string)),
        ("gate", step.gate.as_ref().map(ToString::to_string)),
        (
            "botSeat",
            step.bot_seat.as_ref().map(|s| s.name().to_owned()),
        ),
        ("call", step.call.as_ref().map(ToString::to_string)),
    ];
    view.values.extend(
        facts
            .into_iter()
            .filter_map(|(path, value)| Some(Value::new(path, &value?))),
    );
    if let Some(kind) = step.actor_type {
        view.values.push(Value::new("actorType", kind.word()));
    }
    view
}
