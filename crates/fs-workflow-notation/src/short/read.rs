//! Pattern: Builder - the short TOML form of a flow into the plan values. Floors: the bounds are checked before the text is parsed,
//! unknown keys are refused, exactly one action key per step, ids are unique, every `then` names a step or `end`, no expression string
//! (a `when` is a typed table). A reference to the context is read in its notation spelling and must name a step of this flow.

use std::collections::BTreeSet;

use fs_core_command::WorkflowName;
use fs_core_value::CheckedName as _;
use fs_workflow_plan::{CallRef, Case, Plan, PlanBinding, StepId, TaskStep, Test};
use toml::{Table, Value};

use super::keys::SHORT_KEYS;
use super::parts::{arm, next_of, only_keys, problem, text, with_args};
use super::problem::{FlowProblem, Limits, Profile};

fn step(raw: &Value, ids: &BTreeSet<String>, keys: &[&str]) -> Result<TaskStep, FlowProblem> {
    let table = raw
        .as_table()
        .ok_or_else(|| problem("short-bad-step", "a step must be a table"))?;
    let name = text(table, "id", "a step")?;
    let place = format!("step `{name}`");
    only_keys(table, keys, &place)?;
    for key in ["actor", "gate"] {
        if table.contains_key(key) {
            text(table, key, &place)?;
        }
    }
    let id =
        StepId::parse(name).map_err(|_| problem("short-bad-id", format!("{place}: bad id")))?;
    let actions = ["call", "switch"]
        .iter()
        .filter(|k| table.contains_key(**k))
        .count();
    if actions != 1 {
        return Err(problem(
            "short-bad-step",
            format!("{place}: exactly one action key (call or switch) is needed"),
        ));
    }
    let then = table
        .get("then")
        .map(|_| text(table, "then", &place).and_then(|w| next_of(w, ids, &place)))
        .transpose()?;
    if table.contains_key("call") && table.contains_key("otherwise") {
        return Err(problem(
            "short-bad-step",
            format!("{place}: `otherwise` belongs to a `switch` step, not to a `call`"),
        ));
    }
    let made = if table.contains_key("call") {
        let call = CallRef::parse(text(table, "call", &place)?).map_err(|_| {
            problem(
                "short-bad-call",
                format!("{place}: `call` must read function:version@namespace"),
            )
        })?;
        TaskStep::call_with(id, call, with_args(table, ids, &place)?)
    } else {
        let arms = table
            .get("switch")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                problem(
                    "short-bad-arm",
                    format!("{place}: `switch` must be an array of arms"),
                )
            })?;
        let mut cases = arms
            .iter()
            .map(|a| arm(a, ids, &place))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(other) = table.get("otherwise") {
            let word = other.as_str().ok_or_else(|| {
                problem(
                    "short-not-text",
                    format!("{place}: `otherwise` must be a text"),
                )
            })?;
            cases.push(Case {
                test: Test::And(Vec::new()),
                then: next_of(word, ids, &place)?,
            });
        }
        TaskStep::switch(id, cases)
    };
    Ok(match then {
        Some(next) => made.then(next),
        None => made,
    })
}

/// Reads a flow into the plan values.
///
/// # Errors
/// [`FlowProblem`] (with a stable code): a bound exceeded (checked first), not TOML, an unknown key, a profile other than `data` or `process`,
/// a key the profile does not know (`actor`, `gate` in `data`), a missing or doubled action key, a duplicate or unknown step id, an arm
/// without a typed `when`, a `call` that is no `function:version@namespace`, a reference that is not well formed or names no step.
pub fn read_short(source: &str, limits: &Limits) -> Result<(Plan, Profile), FlowProblem> {
    let limits = limits.tightened();
    if source.len() > limits.file_bytes {
        return Err(problem(
            "short-file-too-large",
            "the file is larger than the limit of a flow file",
        ));
    }
    if source.matches("[[step]]").count() > limits.steps {
        return Err(problem(
            "short-too-many-steps",
            "the flow has more steps than the limit",
        ));
    }
    let doc: Table = source.parse().map_err(|e: toml::de::Error| {
        // a short reason and the line number: the message of the parser quotes the input line, which is never copied into a refusal
        let line = e.span().map_or(1, |span| {
            source[..span.start.min(source.len())].matches('\n').count() + 1
        });
        problem(
            "short-not-toml",
            format!("not TOML at line {line}: {}", e.message()),
        )
    })?;
    only_keys(&doc, &SHORT_KEYS.tables, "the file")?;
    let head = doc
        .get("workflow")
        .and_then(Value::as_table)
        .ok_or_else(|| problem("short-bad-head", "[workflow] is missing"))?;
    only_keys(head, &SHORT_KEYS.workflow, "[workflow]")?;
    if head.contains_key("version") {
        text(head, "version", "[workflow]")?;
    }
    let binding_key = |key: &str| -> Result<Option<String>, FlowProblem> {
        head.contains_key(key)
            .then(|| text(head, key, "[workflow]").map(str::to_owned))
            .transpose()
    };
    let binding = PlanBinding {
        program: binding_key("for")?,
        kind: binding_key("kind")?,
        word: binding_key("word")?,
        variant: binding_key("variant")?,
    };
    let (profile, keys): (Profile, &[&str]) = match text(head, "profile", "[workflow]")? {
        "data" => (Profile::Data, &SHORT_KEYS.data_step),
        "process" => (Profile::Process, &SHORT_KEYS.process_step),
        other => {
            return Err(problem(
                "short-bad-profile",
                format!("[workflow]: the profile `{other}` does not exist (data, process)"),
            ));
        }
    };
    let name = WorkflowName::parse(text(head, "name", "[workflow]")?)
        .map_err(|_| problem("short-bad-head", "[workflow]: bad name"))?;
    let raw = doc
        .get("step")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| problem("short-bad-head", "the flow has no [[step]]"))?;
    let mut ids = BTreeSet::new();
    for each in raw {
        let id = each
            .as_table()
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .ok_or_else(|| problem("short-bad-step", "a step needs an `id`"))?;
        if !ids.insert(id.to_owned()) {
            return Err(problem(
                "short-duplicate-id",
                format!("step `{id}` is there twice"),
            ));
        }
    }
    // the count of the text before the parse is cheap but only knows one spelling (`[[ step ]]` and an inline `step = [...]` pass it): the
    // parsed array is counted again
    if raw.len() > limits.steps {
        return Err(problem(
            "short-too-many-steps",
            "the flow has more steps than the limit",
        ));
    }
    let steps = raw
        .iter()
        .map(|each| step(each, &ids, keys))
        .collect::<Result<Vec<_>, _>>()?;
    let mut plan = Plan::new(name, steps);
    plan.binding = binding;
    Ok((plan, profile))
}
