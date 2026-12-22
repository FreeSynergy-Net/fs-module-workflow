//! Pattern: Codec (Data Mapper) – a [`WorkflowRecord`] and the two layers of the host's layered record (`Fields`), by the field names
//! of the kind sheet of the workflow module (`commands.toml`): `title`, `summary`, `aliases`, `steps` (the owned list: one text per
//! step, in order). The shipped layer also keeps `foreign` (the parts of the workflow without an object) and `shippedVersion`.
//!
//! An own layer states only what the person changed: an absent field is "inherit"; a list stated with no value is the person's
//! empty list (cleared), as the host's resolution rule reads it.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_types::WorkflowName;
use fs_kernel_types::{CheckedName as _, MultilineText, Text};
use fs_object_host::{Layer, LayeredRecord};
use fs_record_words::Fields;
use fs_workflow::{Shown, Workflow};
use fs_workflow_run::{OwnLayer, ShippedLayer, ShippedVersion, WorkflowRecord};

use crate::metadata_wire::{metadata_from_wire, metadata_to_wire};
use crate::wire::{ShownWire, foreign_from_wire, foreign_to_wire, step_from_wire, step_to_wire};

const TITLE: &str = "title";
const SUMMARY: &str = "summary";
const ALIASES: &str = "aliases";
const STEPS: &str = "steps";
const FOREIGN: &str = "foreign";
const VERSION: &str = "shippedVersion";
const METADATA: &str = "metadata";

fn unreadable() -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, "stored-record")
}

fn one(fields: &Fields, key: &str) -> Option<String> {
    fields.get(key).and_then(|v| v.first()).cloned()
}

fn many(fields: &Fields, key: &str) -> Option<Vec<String>> {
    fields.get(key).cloned()
}

/// The shipped layer of a record as fields.
///
/// # Errors
/// `bad-arguments` (`stored-record`): the metadata could not be written as the reader reads it.
pub fn shipped_fields(layer: &ShippedLayer) -> Result<Fields, Refusal> {
    let workflow = &layer.workflow;
    let mut fields = Fields::new();
    fields.insert(TITLE.into(), vec![workflow.title.to_wire()]);
    if let Some(summary) = &workflow.summary {
        fields.insert(SUMMARY.into(), vec![summary.to_wire()]);
    }
    let aliases = workflow.aliases.iter().map(|a| a.as_str().to_owned());
    fields.insert(ALIASES.into(), aliases.collect());
    let steps = workflow.steps().iter().map(step_to_wire);
    fields.insert(STEPS.into(), steps.collect());
    let foreign = workflow.foreign.iter().map(foreign_to_wire);
    fields.insert(FOREIGN.into(), foreign.collect());
    fields.insert(METADATA.into(), metadata_to_wire(&workflow.metadata)?);
    if let Some(version) = &layer.version {
        fields.insert(VERSION.into(), vec![version.to_string()]);
    }
    Ok(fields)
}

/// The own layer of a record as fields (nothing stated = empty fields: the record is as shipped).
#[must_use]
pub fn own_fields(own: &OwnLayer) -> Fields {
    let mut fields = Fields::new();
    if let Some(title) = &own.title {
        fields.insert(TITLE.into(), vec![title.to_wire()]);
    }
    if let Some(summary) = &own.summary {
        fields.insert(SUMMARY.into(), vec![summary.to_wire()]);
    }
    if let Some(aliases) = &own.aliases {
        let names = aliases.iter().map(|a| a.as_str().to_owned());
        fields.insert(ALIASES.into(), names.collect());
    }
    if let Some(steps) = &own.steps {
        fields.insert(STEPS.into(), steps.iter().map(step_to_wire).collect());
    }
    fields
}

fn names(texts: &[String]) -> Result<Vec<WorkflowName>, Refusal> {
    texts
        .iter()
        .map(|t| WorkflowName::parse(t).map_err(|_| unreadable()))
        .collect()
}

fn shipped_from(name: &WorkflowName, fields: &Fields) -> Result<ShippedLayer, Refusal> {
    let title = Shown::<Text>::from_wire(&one(fields, TITLE).ok_or_else(unreadable)?)?;
    let mut workflow = Workflow::new(name.clone(), title);
    if let Some(text) = one(fields, SUMMARY) {
        workflow.summary = Some(Shown::<MultilineText>::from_wire(&text)?);
    }
    workflow.aliases = names(&many(fields, ALIASES).unwrap_or_default())?;
    workflow.foreign = many(fields, FOREIGN)
        .unwrap_or_default()
        .iter()
        .map(|t| foreign_from_wire(t))
        .collect::<Result<_, _>>()?;
    workflow.metadata = metadata_from_wire(&many(fields, METADATA).unwrap_or_default())?;
    for text in many(fields, STEPS).unwrap_or_default() {
        workflow
            .add_step(step_from_wire(&text)?)
            .map_err(|_| unreadable())?;
    }
    let version = one(fields, VERSION)
        .map(|t| ShippedVersion::parse(&t).map_err(|_| unreadable()))
        .transpose()?;
    Ok(ShippedLayer { workflow, version })
}

fn own_from(fields: &Fields) -> Result<OwnLayer, Refusal> {
    // A title or summary stated with no value cannot be "cleared" in this record (they have no empty form): it reads as inherit.
    let title = one(fields, TITLE)
        .map(|t| Shown::<Text>::from_wire(&t))
        .transpose()?;
    let summary = one(fields, SUMMARY)
        .map(|t| Shown::<MultilineText>::from_wire(&t))
        .transpose()?;
    let aliases = many(fields, ALIASES).as_deref().map(names).transpose()?;
    let steps = many(fields, STEPS)
        .map(|texts| texts.iter().map(|t| step_from_wire(t)).collect())
        .transpose()?;
    Ok(OwnLayer {
        title,
        summary,
        aliases,
        steps,
    })
}

/// The record `name` from the host's layered record. `None`: no shipped layer (an own layer without its shipped parent is an
/// orphan: shown by the host's lists, but it has no workflow to run here; see the checklist).
///
/// # Errors
/// `bad-arguments` (`stored-record`): a stored value does not read back as its object.
pub fn record_of(
    name: &WorkflowName,
    layered: &LayeredRecord,
) -> Result<Option<WorkflowRecord>, Refusal> {
    let shipped = layered.layer(Layer::Shipped);
    if shipped.is_empty() {
        return Ok(None);
    }
    Ok(Some(WorkflowRecord {
        parent: shipped_from(name, shipped)?,
        own: own_from(layered.layer(Layer::Own))?,
    }))
}
