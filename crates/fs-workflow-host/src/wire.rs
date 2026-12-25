//! Pattern: Codec (Data Mapper, value side) – the small values of a workflow record as ONE text each, and back.
//!
//! The host keeps a field as a list of texts; a title, a step or a foreign part is more than one text, so each is one JSON text
//! here, written and read in this file only (the edge: parse, don't validate, every value comes back as its own object).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_formats::MediaType;
use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_types::{BasicValue as _, CheckedName as _, MultilineText, ObjectName, Text};
use fs_workflow::{
    ActorType, CallRef, Foreign, ForeignReason, GateName, Shown, Step, StepActor, StepId,
    StepKindWord, TaskKind,
};
use serde_json::{Map, Value, json};

pub(crate) type Back<T> = Result<T, Refusal>;

pub(crate) fn unreadable() -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, "stored-record")
}

fn read(text: &str) -> Back<Map<String, Value>> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(unreadable()),
    }
}

pub(crate) fn word<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

/// A shown title or summary as one text.
pub(crate) trait ShownWire: Sized {
    fn to_wire(&self) -> String;
    fn from_wire(text: &str) -> Back<Self>;
}

macro_rules! shown_wire {
    ($t:ty) => {
        impl ShownWire for Shown<$t> {
            fn to_wire(&self) -> String {
                match self {
                    Shown::Named(name) => json!({ "named": name.to_string() }),
                    Shown::Imported(text) => json!({ "text": text.canonical() }),
                }
                .to_string()
            }

            fn from_wire(text: &str) -> Back<Self> {
                let map = read(text)?;
                if let Some(name) = word(&map, "named") {
                    return ObjectName::parse(name)
                        .map(Shown::Named)
                        .map_err(|_| unreadable());
                }
                let plain = word(&map, "text").ok_or_else(unreadable)?;
                <$t>::parse(plain)
                    .map(Shown::Imported)
                    .map_err(|_| unreadable())
            }
        }
    };
}
shown_wire!(Text);
shown_wire!(MultilineText);

/// One foreign part as one text.
pub(crate) fn foreign_to_wire(part: &Foreign) -> String {
    json!({
        "format": part.format().as_str(),
        "source": part.source().canonical(),
        "reason": part.reason().to_string(),
    })
    .to_string()
}

/// One foreign part from its text.
pub(crate) fn foreign_from_wire(text: &str) -> Back<Foreign> {
    let map = read(text)?;
    let format =
        MediaType::new(word(&map, "format").ok_or_else(unreadable)?).ok_or_else(unreadable)?;
    let source = MultilineText::parse(word(&map, "source").ok_or_else(unreadable)?)
        .map_err(|_| unreadable())?;
    let reason = ForeignReason::parse(word(&map, "reason").ok_or_else(unreadable)?)
        .map_err(|_| unreadable())?;
    Ok(Foreign::new(format, source, reason))
}

/// One step as one text (the position is the place in the list, never written).
pub(crate) fn step_to_wire(step: &Step) -> String {
    let mut map = Map::new();
    map.insert("id".into(), json!(step.id().to_string()));
    let mut put = |key: &str, value: Option<String>| {
        if let Some(value) = value {
            map.insert(key.into(), json!(value));
        }
    };
    put("kind", step.kind_word.as_ref().map(ToString::to_string));
    put("actor", step.actor.map(|a| a.marker().to_owned()));
    put("actorType", step.actor_type.map(|a| a.word().to_owned()));
    put("taskKind", step.task_kind.map(|k| k.word().to_owned()));
    put("gate", step.gate.as_ref().map(ToString::to_string));
    put(
        "botSeat",
        step.bot_seat.as_ref().map(|p| p.name().to_owned()),
    );
    put("summary", step.summary.as_ref().map(ShownWire::to_wire));
    put("call", step.call.as_ref().map(ToString::to_string));
    let foreign: Vec<String> = step.foreign.iter().map(foreign_to_wire).collect();
    map.insert("foreign".into(), json!(foreign));
    crate::wire_parts::put(&mut map, step);
    Value::Object(map).to_string()
}

fn optional<T>(
    map: &Map<String, Value>,
    key: &str,
    parse: impl Fn(&str) -> Back<T>,
) -> Back<Option<T>> {
    word(map, key).map(parse).transpose()
}

/// One step from its text.
pub(crate) fn step_from_wire(text: &str) -> Back<Step> {
    let map = read(text)?;
    let id = StepId::parse(word(&map, "id").ok_or_else(unreadable)?).map_err(|_| unreadable())?;
    let mut step = Step::new(id);
    step.kind_word = optional(&map, "kind", |t| {
        StepKindWord::parse(t).map_err(|_| unreadable())
    })?;
    step.actor = optional(&map, "actor", |t| {
        StepActor::from_marker(t).map_err(|_| unreadable())
    })?;
    step.actor_type = optional(&map, "actorType", |t| {
        ActorType::parse(t).map_err(|_| unreadable())
    })?;
    step.task_kind = optional(&map, "taskKind", |t| {
        TaskKind::parse(t).map_err(|_| unreadable())
    })?;
    step.gate = optional(&map, "gate", |t| {
        GateName::parse(t).map_err(|_| unreadable())
    })?;
    step.bot_seat = optional(&map, "botSeat", |t| {
        fs_kernel_interfaces::object::ProfileRef::named(t)
    })?;
    step.summary = optional(&map, "summary", Shown::<MultilineText>::from_wire)?;
    step.call = optional(&map, "call", |t| {
        CallRef::parse(t).map_err(|_| unreadable())
    })?;
    if let Some(Value::Array(parts)) = map.get("foreign") {
        for part in parts {
            step.foreign
                .push(foreign_from_wire(part.as_str().ok_or_else(unreadable)?)?);
        }
    }
    crate::wire_parts::read(&map, &mut step)?;
    Ok(step)
}
