//! Pattern: Walker – one entry of a `do` list becomes a [`Step`]: the fields that have a place, plus the whole raw task as a
//! foreign part (lossless by construction) and the expressions of the task as a second one.

use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::{BasicValue, CheckedName, MultilineText};
use fs_workflow::{
    ActorType, CallRef, GateName, Shown, Step, StepActor, StepId, StepKindWord, TaskKind,
};
use serde_norway::{Mapping, Value};

use crate::WalkProblem;
use crate::check::SwfCheck;
use crate::expressions::expressions_in;
use crate::foreign_part::foreign;

const ACTOR: &str = "freesynergy.net:actor";
const ACTOR_TYPE: &str = "freesynergy.net:actor-type";
const TASK_KIND: &str = "freesynergy.net:kind";
const GATE: &str = "freesynergy.net:gate";
const BOT_SEAT: &str = "freesynergy.net:bot-seat";
const SUMMARY: &str = "freesynergy.net:summary";

/// The step of one `do` entry (`{id: task}`) and the lines it leaves out.
///
/// # Errors
/// [`WalkProblem::BadStep`] when the entry is not a one-key mapping or its id does not read; [`WalkProblem::Text`] when a
/// part cannot be held as text.
pub fn read_step(entry: &Value, left_out: &mut Vec<String>) -> Result<Step, WalkProblem> {
    let (key, body) = match entry {
        Value::Mapping(m) if m.len() == 1 => m.iter().next().ok_or(WalkProblem::BadStep)?,
        _ => return Err(WalkProblem::BadStep),
    };
    let id_text = key.as_str().ok_or(WalkProblem::BadStep)?;
    let id = StepId::parse(id_text).map_err(|_| WalkProblem::BadStep)?;
    let mut step = Step::new(id);
    let words = StepKindWord::shipped();
    step.kind_word = body
        .as_mapping()
        .and_then(|m| words.into_iter().find(|w| m.contains_key(w.as_str())));
    let meta = body.get("metadata").and_then(Value::as_mapping);
    if let Some(meta) = meta {
        read_metadata(meta, id_text, &mut step, left_out);
    }
    if let Some(call) = body.get("call").and_then(Value::as_str) {
        match CallRef::parse(call) {
            Ok(call) => step.call = Some(call),
            Err(_) => left_out.push(format!("{id_text}: call `{call}` does not read as function:version@namespace; kept in the raw part")),
        }
    }
    let swf = serde_json::to_value(body).map_or_else(
        |e| crate::check::StepCheck {
            rejected: Some(e.to_string()),
            dropped: Vec::new(),
        },
        |json| SwfCheck::task(&json),
    );
    for path in &swf.dropped {
        left_out.push(format!(
            "{id_text}{path}: swf-core drops this key; kept in the raw part"
        ));
    }
    let reason = match (&swf.rejected, &step.kind_word) {
        (Some(why), _) => {
            left_out.push(format!(
                "{id_text}: swf-core refuses this task ({why}); kept in the raw part"
            ));
            "off-spec"
        }
        (None, None) => {
            left_out.push(format!("{id_text}: no known task word; kept whole"));
            "off-spec"
        }
        (None, Some(_)) => "not-in-model",
    };
    crate::step_parts::fill(&mut step, body);
    let mut one = Mapping::new();
    one.insert(key.clone(), body.clone());
    let yaml = serde_norway::to_string(&Value::Mapping(one))
        .map_err(|_| WalkProblem::Text("step yaml"))?;
    step.foreign.push(foreign(&yaml, reason)?);
    let expressions = expressions_in(body);
    if !expressions.is_empty() {
        step.foreign
            .push(foreign(&expressions.join("\n"), "expression")?);
    }
    Ok(step)
}

fn read_metadata(meta: &Mapping, id: &str, step: &mut Step, left_out: &mut Vec<String>) {
    let text = |key: &str| meta.get(key).and_then(Value::as_str);
    let mut bad = |what: &str, value: &str| {
        left_out.push(format!(
            "{id}: {what} `{value}` has no place in the model; kept in the raw part"
        ));
    };
    if let Some(v) = text(ACTOR) {
        match StepActor::from_marker(v) {
            Ok(a) => step.actor = Some(a),
            Err(_) => bad("actor", v),
        }
    }
    if let Some(v) = text(ACTOR_TYPE) {
        match ActorType::parse(v) {
            Ok(a) => step.actor_type = Some(a),
            Err(_) => bad("actor-type", v),
        }
    }
    if let Some(v) = text(TASK_KIND) {
        match TaskKind::parse(v) {
            Ok(k) => step.task_kind = Some(k),
            Err(_) => bad("kind", v),
        }
    }
    if let Some(v) = text(GATE) {
        match GateName::parse(v) {
            Ok(g) => step.gate = Some(g),
            Err(_) => bad("gate", v),
        }
    }
    if let Some(v) = text(BOT_SEAT) {
        match ProfileRef::named(v) {
            Ok(p) => step.bot_seat = Some(p),
            Err(_) => bad("bot-seat", v),
        }
    }
    if let Some(v) = text(SUMMARY) {
        match MultilineText::parse(v) {
            Ok(t) => step.summary = Some(Shown::Imported(t)),
            Err(_) => bad("summary", v),
        }
    }
}
