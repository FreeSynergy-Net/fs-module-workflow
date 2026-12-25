//! Pattern: Codec (Data Mapper, value side) – the typed parts of a step (`with`, `do`, `switch`, `set`, `then`) as JSON inside the step text.
//!
//! Written and read here only; every value comes back as its own object (parse, don't validate).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_decision::Answer;
use fs_kernel_types::CheckedName as _;
use fs_workflow::{
    Arg, ArgValue, Case, Compare, ContextRef, FieldName, InputRef, MetadataValue, Next, SetPart,
    SetValue, Step, StepId, Test,
};
use serde_json::{Map, Value, json};

use crate::wire::{Back, unreadable, word};

/// Writes the typed parts of `step` into its JSON map.
pub(crate) fn put(map: &mut Map<String, Value>, step: &Step) {
    if !step.with.is_empty() {
        map.insert("with".into(), step.with.iter().map(arg_to_json).collect());
    }
    if !step.body.is_empty() {
        let ids: Vec<String> = step.body.iter().map(ToString::to_string).collect();
        map.insert("body".into(), json!(ids));
    }
    if !step.cases.is_empty() {
        map.insert(
            "cases".into(),
            step.cases.iter().map(case_to_json).collect(),
        );
    }
    if let Some(set) = &step.set {
        map.insert("set".into(), set_to_json(set));
    }
    if let Some(next) = &step.then {
        map.insert("then".into(), next_to_json(next));
    }
    if !step.unread_parts.is_empty() {
        map.insert("unread".into(), json!(step.unread_parts));
    }
}

/// Reads the typed parts of a step from its JSON map.
pub(crate) fn read(map: &Map<String, Value>, step: &mut Step) -> Back<()> {
    if let Some(Value::Array(list)) = map.get("with") {
        step.with = list.iter().map(arg_from_json).collect::<Back<_>>()?;
    }
    if let Some(Value::Array(list)) = map.get("body") {
        for id in list {
            let id = id.as_str().ok_or_else(unreadable)?;
            step.body.push(StepId::parse(id).map_err(|_| unreadable())?);
        }
    }
    if let Some(Value::Array(list)) = map.get("cases") {
        step.cases = list.iter().map(case_from_json).collect::<Back<_>>()?;
    }
    if let Some(v) = map.get("set") {
        step.set = Some(set_from_json(v)?);
    }
    if let Some(v) = map.get("then") {
        step.then = Some(next_from_json(v)?);
    }
    if let Some(Value::Array(list)) = map.get("unread") {
        for part in list {
            step.unread_parts
                .push(part.as_str().ok_or_else(unreadable)?.to_owned());
        }
    }
    Ok(())
}

fn arg_to_json(arg: &Arg) -> Value {
    let (kind, value) = match arg.value() {
        ArgValue::Literal(text) => ("literal", text.clone()),
        other => (
            if matches!(other, ArgValue::Input(_)) {
                "input"
            } else {
                "context"
            },
            arg.shown(),
        ),
    };
    json!({ "path": arg.path(), "kind": kind, "value": value })
}

fn arg_from_json(value: &Value) -> Back<Arg> {
    let map = value.as_object().ok_or_else(unreadable)?;
    let path = word(map, "path").ok_or_else(unreadable)?;
    let text = word(map, "value").ok_or_else(unreadable)?;
    match word(map, "kind") {
        Some("literal") => Ok(Arg::literal(path, text)),
        Some("input") => InputRef::parse(text)
            .map(|r| Arg::input(path, r))
            .ok_or_else(unreadable),
        Some("context") => ContextRef::parse(text)
            .map(|r| Arg::context(path, r))
            .ok_or_else(unreadable),
        _ => Err(unreadable()),
    }
}

fn value_to_json(value: &MetadataValue) -> Value {
    match value {
        MetadataValue::Text(t) => json!({ "text": t }),
        MetadataValue::Whole(n) => json!({ "whole": n }),
        MetadataValue::Flag(f) => json!({ "flag": f }),
        _ => Value::Null,
    }
}

fn value_from_json(value: &Value) -> Back<MetadataValue> {
    let map = value.as_object().ok_or_else(unreadable)?;
    if let Some(t) = word(map, "text") {
        return Ok(MetadataValue::Text(t.to_owned()));
    }
    if let Some(n) = map.get("whole").and_then(Value::as_i64) {
        return Ok(MetadataValue::Whole(n));
    }
    map.get("flag")
        .and_then(Value::as_bool)
        .map(MetadataValue::Flag)
        .ok_or_else(unreadable)
}

fn answer_word(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "yes",
        Answer::No => "no",
        Answer::Open => "open",
    }
}

fn answer_from(text: &str) -> Back<Answer> {
    match text {
        "yes" => Ok(Answer::Yes),
        "no" => Ok(Answer::No),
        "open" => Ok(Answer::Open),
        _ => Err(unreadable()),
    }
}

fn test_to_json(test: &Test) -> Value {
    match test {
        Test::Answer { of, on } => {
            json!({ "answer": { "of": of.to_string(), "on": answer_word(*on) } })
        }
        Test::Field {
            of,
            field,
            compare,
            default,
        } => {
            let (op, value) = match compare {
                Compare::Equals(v) => ("equals", value_to_json(v)),
                Compare::NotEquals(v) => ("not-equals", value_to_json(v)),
                Compare::AtLeast(n) => ("at-least", json!(n)),
            };
            json!({ "field": {
                "of": of.to_string(), "name": field.as_str(), "op": op, "value": value,
                "default": default.as_ref().map(value_to_json),
            } })
        }
        Test::And(parts) => json!({ "and": parts.iter().map(test_to_json).collect::<Vec<_>>() }),
    }
}

fn test_from_json(value: &Value) -> Back<Test> {
    let map = value.as_object().ok_or_else(unreadable)?;
    let step = |m: &Map<String, Value>| {
        StepId::parse(word(m, "of").ok_or_else(unreadable)?).map_err(|_| unreadable())
    };
    if let Some(Value::Object(a)) = map.get("answer") {
        return Ok(Test::Answer {
            of: step(a)?,
            on: answer_from(word(a, "on").ok_or_else(unreadable)?)?,
        });
    }
    if let Some(Value::Array(parts)) = map.get("and") {
        return parts
            .iter()
            .map(test_from_json)
            .collect::<Back<Vec<_>>>()
            .map(Test::And);
    }
    let Some(Value::Object(f)) = map.get("field") else {
        return Err(unreadable());
    };
    let raw = f.get("value").ok_or_else(unreadable)?;
    let compare = match word(f, "op") {
        Some("equals") => Compare::Equals(value_from_json(raw)?),
        Some("not-equals") => Compare::NotEquals(value_from_json(raw)?),
        Some("at-least") => Compare::AtLeast(raw.as_i64().ok_or_else(unreadable)?),
        _ => return Err(unreadable()),
    };
    let default = match f.get("default") {
        None | Some(Value::Null) => None,
        Some(v) => Some(value_from_json(v)?),
    };
    Ok(Test::Field {
        of: step(f)?,
        field: FieldName::parse(word(f, "name").ok_or_else(unreadable)?).ok_or_else(unreadable)?,
        compare,
        default,
    })
}

fn next_to_json(next: &Next) -> Value {
    match next {
        Next::Continue => json!("continue"),
        Next::End => json!("end"),
        Next::Goto(id) => json!({ "goto": id.to_string() }),
    }
}

fn next_from_json(value: &Value) -> Back<Next> {
    match value {
        Value::String(s) if s == "continue" => Ok(Next::Continue),
        Value::String(s) if s == "end" => Ok(Next::End),
        Value::Object(m) => StepId::parse(word(m, "goto").ok_or_else(unreadable)?)
            .map(Next::Goto)
            .map_err(|_| unreadable()),
        _ => Err(unreadable()),
    }
}

fn case_to_json(case: &Case) -> Value {
    json!({ "test": test_to_json(&case.test), "then": next_to_json(&case.then) })
}

fn case_from_json(value: &Value) -> Back<Case> {
    let map = value.as_object().ok_or_else(unreadable)?;
    Ok(Case {
        test: test_from_json(map.get("test").ok_or_else(unreadable)?)?,
        then: next_from_json(map.get("then").ok_or_else(unreadable)?)?,
    })
}

fn set_to_json(set: &SetPart) -> Value {
    let value = match &set.value {
        SetValue::Literal(v) => json!({ "literal": value_to_json(v) }),
        SetValue::Context(r) => json!({ "context": r.to_string() }),
    };
    json!({ "field": set.field.as_str(), "value": value })
}

fn set_from_json(value: &Value) -> Back<SetPart> {
    let map = value.as_object().ok_or_else(unreadable)?;
    let field =
        FieldName::parse(word(map, "field").ok_or_else(unreadable)?).ok_or_else(unreadable)?;
    let inner = map
        .get("value")
        .and_then(Value::as_object)
        .ok_or_else(unreadable)?;
    let value = if let Some(v) = inner.get("literal") {
        SetValue::Literal(value_from_json(v)?)
    } else {
        SetValue::Context(
            ContextRef::parse(word(inner, "context").ok_or_else(unreadable)?)
                .ok_or_else(unreadable)?,
        )
    };
    Ok(SetPart { field, value })
}
