//! Pattern: Adapter (swf task -> typed step parts) – reads the parts of one task that `fs_workflow::Step` types: the arguments (`with`), the
//! members of a `do`, the cases of a `switch`, the one value of a `set` and the flow directive `then`.
//!
//! The importer fills the typed fields once; the runner reads ONLY those (no second read path). Fail closed: a part that does not read as one
//! of the closed shapes below is NOT guessed: its name goes into `Step::unread_parts` (the raw task stays whole in the foreign part, so the
//! import stays lossless) and the runner refuses the step until the workflow is re-imported from a file that reads.
//!
//! * `with`: a mapping of scalars; a value that holds `${` must be exactly `${ .input.<field> }` or `${ $context.<step>.<field> }`.
//! * `do`: a list of `{id: task}`; the members are the ids, in order.
//! * `switch`: a list of `{name: {when: '${ ... }', then: <target>}}`; an arm holds exactly `when` and `then` (an unknown key is unread).
//! * `then`: `continue`, `end` / `exit`, or the id of a step.

use fs_kernel_decision::Answer;
use fs_kernel_types::CheckedName as _;
use fs_workflow::{
    Arg, Case, Compare, ContextRef, FieldName, InputRef, MetadataValue, Next, RESERVED_ANSWER,
    SetPart, SetValue, Step, StepId, Test,
};
use serde_norway::Value as Yaml;

/// Fills the typed parts of `step` from its raw `task`; the name of every part that does not read goes into `step.unread_parts`.
pub(crate) fn fill(step: &mut Step, task: &Yaml) {
    let Yaml::Mapping(task) = task else {
        return;
    };
    let mut unread = |part: &'static str| step.unread_parts.push(part.to_owned());
    let mut read = Parts::default();
    if let Some(v) = task.get("with") {
        match with(v) {
            Ok(x) => read.with = x,
            Err(p) => unread(p),
        }
    }
    if let Some(v) = task.get("do") {
        match body(v) {
            Ok(x) => read.body = x,
            Err(p) => unread(p),
        }
    }
    if let Some(v) = task.get("switch") {
        match cases(v) {
            Ok(x) => read.cases = x,
            Err(p) => unread(p),
        }
    }
    if let Some(v) = task.get("set") {
        match set_part(v) {
            Ok(x) => read.set = Some(x),
            Err(p) => unread(p),
        }
    }
    if let Some(v) = task.get("then") {
        match flow(v) {
            Ok(x) => read.then = Some(x),
            Err(p) => unread(p),
        }
    }
    step.with = read.with;
    step.body = read.body;
    step.cases = read.cases;
    step.set = read.set;
    step.then = read.then;
}

#[derive(Default)]
struct Parts {
    with: Vec<Arg>,
    body: Vec<StepId>,
    cases: Vec<Case>,
    set: Option<SetPart>,
    then: Option<Next>,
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
    // an arm holds exactly `when` and `then`: a key this reader does not know could carry a condition (fail closed)
    if body.len() != 2 {
        return Err("switch");
    }
    let when = body.get("when").and_then(Yaml::as_str).ok_or("switch")?;
    let test = parse_test(when).ok_or("switch")?;
    let then = body.get("then").ok_or("switch").and_then(flow)?;
    Ok(Case { test, then })
}

/// `${ <term> && <term> }`: the closed tests of a `switch` (answer, or one typed field), joined by `&&`. The text is split on `&&` first, so a quoted
/// literal that holds `&&` is REFUSED (fails closed, A2 K1); in a term the first of `==`, `!=`, `>=` is the operator and the rest is the value, so a
/// quoted literal that holds an operator reads as that text, and a misplaced operator makes no known shape and is refused.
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
