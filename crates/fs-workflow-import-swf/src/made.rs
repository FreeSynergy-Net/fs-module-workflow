//! Pattern: Adapter (our objects to the generic reading) – a [`Workflow`] as the things to make: the record `workflows`
//! (place 0) and one added `step.add` per step, each with the fields of `commands.toml`.

use fs_kernel_interfaces::object::{Made, Reading};
use fs_kernel_types::{BasicValue, CheckedName};
use fs_workflow::{Foreign, Shown, Step, Workflow};

/// The word that makes the workflow record.
pub const WORKFLOW_WORD: &str = "create";
/// The word that adds a step to the workflow of this reading.
pub const STEP_WORD: &str = "step.add";

/// The reading of `workflow`: place 0 is the workflow, place 1.. the steps in order.
#[must_use]
pub fn reading_of(workflow: &Workflow) -> Reading {
    let mut reading = Reading::default();
    let mut head = Made::record(0)
        .with("name", workflow.name().as_str())
        .with("title", &shown_text(&workflow.title))
        .with("foreignCount", &workflow.foreign_count().to_string());
    if let Some(summary) = &workflow.summary {
        head = head.with("summary", &shown_text(summary));
    }
    for alias in &workflow.aliases {
        head = head.with("aliases", alias.as_str());
    }
    for part in &workflow.foreign {
        head = head.with("foreign", &part.source().canonical());
    }
    reading.made.push(head);
    for step in workflow.steps() {
        let place = step.position() + 1;
        reading.made.push(step_made(place, step));
    }
    reading
}

fn step_made(place: u32, step: &Step) -> Made {
    let mut made = Made::added(place, STEP_WORD, 0).with("step", step.id().as_str());
    if let Some(word) = &step.kind_word {
        made = made.with("kindWord", word.as_str());
    }
    if let Some(actor) = step.actor {
        made = made.with("actor", actor.marker());
    }
    if let Some(kind) = step.actor_type {
        made = made.with("actorType", kind.word());
    }
    if let Some(kind) = step.task_kind {
        made = made.with("taskKind", kind.word());
    }
    if let Some(gate) = &step.gate {
        made = made.with("gate", gate.as_str());
    }
    if let Some(seat) = &step.bot_seat {
        made = made.with("botSeat", seat.name());
    }
    if let Some(summary) = &step.summary {
        made = made.with("summary", &shown_text(summary));
    }
    if let Some(call) = &step.call {
        made = made.with("call", &call.to_string());
    }
    step.foreign.iter().fold(made, |m, part: &Foreign| {
        m.with("foreign", &part.source().canonical())
    })
}

/// The text of a shown value: the imported text, or the name of the text object.
fn shown_text<T: BasicValue>(shown: &Shown<T>) -> String {
    match shown {
        Shown::Named(name) => name.to_string(),
        Shown::Imported(text) => text.canonical(),
    }
}
