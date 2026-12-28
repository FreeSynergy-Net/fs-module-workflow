//! Pattern: Specification – the parts of a flow file that more than one place reads: the typed `when` of an arm, the `then` words, the texts, the references of a
//! `with` table.

use std::collections::BTreeSet;

use fs_core_value::{CheckedName as _, ContextRef, StepName};
use fs_workflow_plan::{Arg, Case, Compare, FieldName, Next, StepAnswer, StepId, Test, TypedValue};
use toml::{Table, Value};

use super::keys::SHORT_KEYS;
use super::problem::FlowProblem;
use crate::context::scan_reference;

pub(super) fn problem(code: &'static str, text: impl Into<String>) -> FlowProblem {
    FlowProblem::new(code, text)
}

pub(super) fn only_keys(table: &Table, allowed: &[&str], place: &str) -> Result<(), FlowProblem> {
    match table.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(key) => Err(problem(
            "short-unknown-key",
            format!("{place}: unknown key `{key}`"),
        )),
        None => Ok(()),
    }
}

pub(super) fn text<'a>(table: &'a Table, key: &str, place: &str) -> Result<&'a str, FlowProblem> {
    table
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| problem("short-not-text", format!("{place}: `{key}` must be a text")))
}

pub(super) fn next_of(
    word: &str,
    ids: &BTreeSet<String>,
    place: &str,
) -> Result<Next, FlowProblem> {
    if word == "end" {
        return Ok(Next::End);
    }
    if !ids.contains(word) {
        return Err(problem(
            "short-unknown-step",
            format!("{place}: `{word}` is no step of this flow"),
        ));
    }
    let id = StepId::parse(word)
        .map_err(|_| problem("short-bad-id", format!("{place}: bad step id `{word}`")))?;
    Ok(Next::Goto(id))
}

pub(super) fn step_ref(
    word: &str,
    ids: &BTreeSet<String>,
    place: &str,
) -> Result<StepId, FlowProblem> {
    if !ids.contains(word) {
        return Err(problem(
            "short-unknown-step",
            format!("{place}: `{word}` is no step of this flow"),
        ));
    }
    StepId::parse(word)
        .map_err(|_| problem("short-bad-id", format!("{place}: bad step id `{word}`")))
}

pub(super) fn arm(raw: &Value, ids: &BTreeSet<String>, place: &str) -> Result<Case, FlowProblem> {
    let table = raw
        .as_table()
        .ok_or_else(|| problem("short-bad-arm", format!("{place}: an arm must be a table")))?;
    only_keys(table, &SHORT_KEYS.arm, place)?;
    let when = table.get("when").and_then(Value::as_table).ok_or_else(|| {
        problem(
            "short-bad-arm",
            format!("{place}: an arm needs a typed `when` table (a forgotten `when` is an error)"),
        )
    })?;
    only_keys(when, &SHORT_KEYS.when, place)?;
    let of = step_ref(text(when, "step", place)?, ids, place)?;
    let test = match text(when, "test", place)? {
        "answer" => {
            let word = text(when, "equals", place)?;
            let on = StepAnswer::parse(word).ok_or_else(|| {
                problem(
                    "short-bad-answer",
                    format!("{place}: `{word}` is not yes, no or open"),
                )
            })?;
            Test::Answer { of, on }
        }
        "field" => {
            let name = text(when, "field", place)?;
            let field = FieldName::parse(name).ok_or_else(|| {
                problem(
                    "short-bad-field",
                    format!("{place}: bad field name `{name}`"),
                )
            })?;
            let whole = when
                .get("equals")
                .and_then(Value::as_integer)
                .ok_or_else(|| {
                    problem(
                        "short-bad-field",
                        format!("{place}: `equals` of a field test must be a whole number"),
                    )
                })?;
            Test::Field {
                of,
                field,
                compare: Compare::Equals(TypedValue::Whole(whole)),
                default: None,
            }
        }
        other => {
            return Err(problem(
                "short-bad-test",
                format!("{place}: the test `{other}` does not exist (answer, field)"),
            ));
        }
    };
    let then = next_of(text(table, "then", place)?, ids, place)?;
    Ok(Case { test, then })
}

/// The reference a `with` value is, when it is one: it must name a step of this flow, and a step whose id is no kebab name cannot be named.
pub(super) fn reference(
    value: &str,
    ids: &BTreeSet<String>,
    place: &str,
) -> Result<Option<ContextRef>, FlowProblem> {
    match scan_reference(value) {
        Ok(None) => Ok(None),
        Ok(Some(found)) => {
            if let ContextRef::Step { step, .. } = &found
                && !ids.contains(step.as_str())
            {
                return Err(problem(
                    "short-unknown-step",
                    format!("{place}: `{}` is no step of this flow", step.as_str()),
                ));
            }
            Ok(Some(found))
        }
        Err(_) => {
            let named = value
                .trim_start_matches("${")
                .trim()
                .trim_start_matches("$context.")
                .trim_start_matches(".step.")
                .split('.')
                .next()
                .unwrap_or_default();
            if ids.contains(named) && StepName::parse(named).is_err() {
                return Err(problem(
                    "reference-step-not-kebab",
                    format!(
                        "{place}: the step `{named}` has no kebab-case id and cannot be referenced"
                    ),
                ));
            }
            Err(problem(
                "short-reference-form",
                format!("{place}: a reference to the context is not well formed"),
            ))
        }
    }
}

pub(super) fn with_args(
    table: &Table,
    ids: &BTreeSet<String>,
    place: &str,
) -> Result<Vec<Arg>, FlowProblem> {
    let mut with = Vec::new();
    if let Some(given) = table.get("with") {
        let given = given
            .as_table()
            .ok_or_else(|| problem("short-bad-with", format!("{place}: `with` must be a table")))?;
        for (key, value) in given {
            let value = value.as_str().ok_or_else(|| {
                problem(
                    "short-bad-with",
                    format!("{place}: `with.{key}` must be a text"),
                )
            })?;
            with.push(match reference(value, ids, place)? {
                Some(found) => Arg::reference(key, found),
                None => Arg::literal(key, value),
            });
        }
    }
    Ok(with)
}
