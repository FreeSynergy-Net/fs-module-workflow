//! Pattern: Adapter (over the foreign part of a step) – reads the parts of a task that `fs_workflow::Step` has no field for: the
//! arguments (`with`), the members of a `do`, the cases of a `switch` and the flow directive `then`.
//!
//! `fs_workflow::Step` is a released standard crate and keeps exactly these parts inside its `foreign` data: the raw task as YAML
//! (`{id: {call: ..., with: ..., do: ...}}`, format `application/yaml`). This module reads that text, and nothing else; it never
//! changes the standard crate. Fail closed: a part that does not read as one of the closed shapes below is refused, never guessed.
//!
//! * `with`: a mapping of scalars; a value that holds `${` must be exactly `${ .input.<field> }` (an [`InputRef`]), any other expression is refused.
//! * `do`: a list of `{id: task}`; the members are the ids, in order (the importer of S3 makes them steps of the flat plan).
//! * `switch`: a list of `{name: {when: '${ $context.<step>.answer == "yes" }', then: <target>}}`; only that one test is read.
//! * `then`: `continue`, `end` / `exit`, or the id of a step.

use fs_kernel_decision::Answer;
use fs_kernel_types::{BasicValue as _, CheckedName};
use fs_workflow::{MetadataValue, Step, StepId};
use serde_norway::{Mapping, Value as Yaml};

use fs_workflow::Arg;
use fs_workflow::{ContextRef, InputRef};

use crate::RESERVED_ANSWER;
use fs_workflow::{Case, Compare, FieldName, Next, SetPart, SetValue, Test};

/// What the standard step cannot carry, read from its raw task.
#[derive(Debug, Default)]
pub struct Parts {
    /// `with`, by field name.
    pub with: Vec<Arg>,
    /// The ids of the members of a `do`.
    pub body: Vec<StepId>,
    /// The branches of a `switch`.
    pub cases: Vec<Case>,
    /// The one value of a `set`.
    pub set: Option<SetPart>,
    /// The flow directive.
    pub then: Option<Next>,
}

/// The raw task of `step`: the first foreign part that is a one-key mapping under the id of the step.
fn raw_task(step: &Step) -> Option<Mapping> {
    step.foreign.iter().find_map(|part| {
        let Yaml::Mapping(one) = serde_norway::from_str(&part.source().canonical()).ok()? else {
            return None;
        };
        match one.get(step.id().as_str())? {
            Yaml::Mapping(task) => Some(task.clone()),
            _ => None,
        }
    })
}

/// Reads the parts of `step`; a step with no raw task has none.
///
/// # Errors
/// The name of the part that does not read as its closed shape.
pub fn read(step: &Step) -> Result<Parts, &'static str> {
    let Some(task) = raw_task(step) else {
        return Ok(Parts::default());
    };
    Ok(Parts {
        with: task.get("with").map(with).transpose()?.unwrap_or_default(),
        body: task.get("do").map(body).transpose()?.unwrap_or_default(),
        cases: task
            .get("switch")
            .map(cases)
            .transpose()?
            .unwrap_or_default(),
        set: task.get("set").map(set_part).transpose()?,
        then: task.get("then").map(flow).transpose()?,
    })
}

/// `with`: a mapping of scalars; a string that holds `${` must BE `${ .input.<field> }` or `${ $context.<step>.<field> }` whole (F1: no text around it, no other form).
fn with(value: &Yaml) -> Result<Vec<Arg>, &'static str> {
    let Yaml::Mapping(map) = value else {
        return Err("with");
    };
    map.iter()
        .map(|(key, value)| {
            let path = key.as_str().ok_or("with")?;
            let text = match value {
                Yaml::String(text) if text.contains("${") => {
                    return InputRef::parse(text)
                        .map(|reference| Arg::input(path, reference))
                        .or_else(|| ContextRef::parse(text).map(|r| Arg::context(path, r)))
                        .ok_or("with");
                }
                Yaml::String(text) => text.clone(),
                Yaml::Bool(flag) => flag.to_string(),
                Yaml::Number(number) => number.to_string(),
                _ => return Err("with"),
            };
            Ok(Arg::literal(path, &text))
        })
        .collect()
}

fn body(value: &Yaml) -> Result<Vec<StepId>, &'static str> {
    let Yaml::Sequence(list) = value else {
        return Err("do");
    };
    list.iter()
        .map(|entry| {
            let Yaml::Mapping(one) = entry else {
                return Err("do");
            };
            let mut keys = one.keys();
            match (keys.next().and_then(Yaml::as_str), keys.next()) {
                (Some(id), None) => StepId::parse(id).map_err(|_| "do"),
                _ => Err("do"),
            }
        })
        .collect()
}

fn cases(value: &Yaml) -> Result<Vec<Case>, &'static str> {
    let Yaml::Sequence(list) = value else {
        return Err("switch");
    };
    list.iter().map(case).collect()
}

fn case(entry: &Yaml) -> Result<Case, &'static str> {
    let Yaml::Mapping(one) = entry else {
        return Err("switch");
    };
    let mut values = one.values();
    let (Some(Yaml::Mapping(body)), None) = (values.next(), values.next()) else {
        return Err("switch");
    };
    let when = body.get("when").and_then(Yaml::as_str).ok_or("switch")?;
    let test = parse_test(when).ok_or("switch")?;
    let then = body.get("then").ok_or("switch").and_then(flow)?;
    Ok(Case { test, then })
}

/// `${ <term> && <term> }`: the closed tests of a `switch` (answer, or one typed field), joined by `&&`. The text is split on the operators, so
/// a quoted literal that holds `==`, `!=`, `>=` or `&&` is REFUSED (fails closed, A2 K1).
fn parse_test(when: &str) -> Option<Test> {
    let inner = when.trim().strip_prefix("${")?.strip_suffix('}')?.trim();
    let mut parts = inner
        .split("&&")
        .map(|term| term_test(term.trim()))
        .collect::<Option<Vec<_>>>()?;
    match parts.len() {
        0 => None,
        1 => parts.pop(),
        _ => Some(Test::And(parts)),
    }
}

/// One term: `$context.<step>.answer == "yes"` or `$context.<step>.<field> ==|!=|>= <value>`.
fn term_test(term: &str) -> Option<Test> {
    let (left, op, right) = ["==", "!=", ">="].into_iter().find_map(|op| {
        term.split_once(op)
            .map(|(left, right)| (left.trim(), op, right.trim()))
    })?;
    let reference = ContextRef::parse(&format!("${{ {left} }}"));
    if left.ends_with(".answer") && op != "==" {
        // `answer` is the decision of a step: only `== <answer word>` reads it (A2 M3)
        return None;
    }
    if op == "==" && left.ends_with(".answer") {
        let step = left.strip_prefix("$context.")?.strip_suffix(".answer")?;
        return Some(Test::Answer {
            of: StepId::parse(step).ok()?,
            on: answer(right.trim_matches('"'))?,
        });
    }
    let reference = reference?;
    let compare = match op {
        "==" => Compare::Equals(typed(right)?),
        "!=" => Compare::NotEquals(typed(right)?),
        _ => Compare::AtLeast(right.parse().ok()?),
    };
    Some(Test::Field {
        of: reference.step().clone(),
        field: reference.field().clone(),
        compare,
        default: None,
    })
}

/// A literal: `"text"`, a whole number or `true` / `false`.
fn typed(text: &str) -> Option<MetadataValue> {
    if let Some(quoted) = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        return Some(MetadataValue::Text(quoted.to_owned()));
    }
    match text {
        "true" => Some(MetadataValue::Flag(true)),
        "false" => Some(MetadataValue::Flag(false)),
        number => number.parse().ok().map(MetadataValue::Whole),
    }
}

/// The three words of an answer (a closed set of three, read in this one place).
fn answer(word: &str) -> Option<Answer> {
    match word {
        "yes" => Some(Answer::Yes),
        "no" => Some(Answer::No),
        "open" => Some(Answer::Open),
        _ => None,
    }
}

fn flow(value: &Yaml) -> Result<Next, &'static str> {
    match value.as_str().ok_or("then")? {
        "continue" => Ok(Next::Continue),
        "end" | "exit" => Ok(Next::End),
        id => StepId::parse(id).map(Next::Goto).map_err(|_| "then"),
    }
}

/// `set`: a mapping with exactly ONE entry, `<field>: <literal>` or `<field>: ${ $context.<step>.<field> }`; the field is never the reserved
/// `answer`, a number must be a whole number, anything else is refused.
fn set_part(value: &Yaml) -> Result<SetPart, &'static str> {
    let Yaml::Mapping(map) = value else {
        return Err("set");
    };
    let mut entries = map.iter();
    let (Some((key, value)), None) = (entries.next(), entries.next()) else {
        return Err("set");
    };
    let field = key
        .as_str()
        .and_then(FieldName::parse)
        .filter(|f| f.as_str() != RESERVED_ANSWER)
        .ok_or("set")?;
    let value = match value {
        Yaml::String(text) if text.contains("${") => {
            // a reference to the reserved `answer` is the decision of a step, never a copyable value (A2 K1)
            let reference = ContextRef::parse(text)
                .filter(|r| r.field().as_str() != RESERVED_ANSWER)
                .ok_or("set")?;
            SetValue::Context(reference)
        }
        Yaml::String(text) => SetValue::Literal(MetadataValue::Text(text.clone())),
        Yaml::Bool(flag) => SetValue::Literal(MetadataValue::Flag(*flag)),
        Yaml::Number(number) => {
            SetValue::Literal(MetadataValue::Whole(number.as_i64().ok_or("set")?))
        }
        _ => return Err("set"),
    };
    Ok(SetPart { field, value })
}
