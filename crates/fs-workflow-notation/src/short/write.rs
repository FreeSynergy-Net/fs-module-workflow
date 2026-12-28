//! Pattern: Builder (the inverse of [`super::read_short`]) - the plan values as the short TOML text.
//!
//! One canonical text per plan: the same plan always gives the same bytes, and `read_short(write_short(plan))` is the plan again (the
//! round-trip rows). The text is written with a fixed key order, so comments the caller hands in stay where they are put (a comment is
//! content: the leading lines are kept as `#` lines, never dropped). A shape the short form cannot say yet is refused with a sentence (the
//! key table grows first, then this writer follows). A reference is printed in the core spelling, `${ .step.<step>.<field> }`.

use std::fmt::Write as _;

use fs_core_value::CheckedName as _;
use fs_workflow_plan::{ArgValue, Case, Compare, Next, Plan, TaskStep, Test, TypedValue};

use super::keys::SHORT_KEYS;
use super::problem::{FlowProblem, Profile};

fn problem(text: impl Into<String>) -> FlowProblem {
    FlowProblem::new("short-not-writable", text)
}

/// The plan as short TOML text of the given `profile`; `comments` come first, one `#` line each.
///
/// # Errors
/// [`FlowProblem`] (`short-not-writable`): a step kind, a test or a `then` that the short form has no key for yet.
pub fn write_short(
    plan: &Plan,
    profile: Profile,
    comments: &[&str],
) -> Result<String, FlowProblem> {
    let [workflow, step_table] = SHORT_KEYS.tables;
    let mut out = String::new();
    for comment in comments {
        // a comment is one `#` line per line break; control characters are dropped (a comment never carries TOML into the file)
        for line in comment.split(['\n', '\r']) {
            let clean: String = line
                .chars()
                .filter(|c| !c.is_control() || *c == '\t')
                .collect();
            let _ = writeln!(out, "# {clean}");
        }
    }
    let _ = writeln!(out, "[{workflow}]");
    let _ = writeln!(out, "name = {}", quote(plan.name.as_str()));
    let _ = writeln!(out, "profile = {}", quote(profile.word()));
    for (key, value) in [
        ("for", &plan.binding.program),
        ("kind", &plan.binding.kind),
        ("word", &plan.binding.word),
        ("variant", &plan.binding.variant),
    ] {
        if let Some(value) = value {
            let _ = writeln!(out, "{key} = {}", quote(value));
        }
    }
    for step in &plan.steps {
        out.push('\n');
        write_step(step, step_table, &mut out)?;
    }
    Ok(out)
}

fn quote(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

fn next_word(next: &Next, place: &str) -> Result<String, FlowProblem> {
    match next {
        Next::End => Ok("end".to_owned()),
        Next::Goto(id) => Ok(id.to_string()),
        Next::Continue => Err(problem(format!(
            "{place}: `continue` is the absence of `then`, it has no word in the short form"
        ))),
    }
}

fn write_step(step: &TaskStep, table: &str, out: &mut String) -> Result<(), FlowProblem> {
    let place = format!("step `{}`", step.id);
    let _ = writeln!(out, "[[{table}]]");
    let _ = writeln!(out, "id = {}", quote(&step.id.to_string()));
    match step.key.as_str() {
        "call" => {
            let call = step
                .call
                .as_ref()
                .ok_or_else(|| problem(format!("{place}: a call step without a call")))?;
            let _ = writeln!(out, "call = {}", quote(&call.to_string()));
        }
        "switch" => {
            let (arms, other) = split_otherwise(&step.cases, &place)?;
            if let Some(then) = other {
                let _ = writeln!(out, "otherwise = {}", quote(&next_word(then, &place)?));
            }
            if let Some(next) = &step.then {
                let _ = writeln!(out, "then = {}", quote(&next_word(next, &place)?));
            }
            for case in arms {
                out.push_str(&arm(case, table, &place)?);
            }
            return Ok(());
        }
        other => {
            return Err(problem(format!(
                "{place}: the task key `{other}` is not in the short form yet (call, switch)"
            )));
        }
    }
    if let Some(next) = &step.then {
        let _ = writeln!(out, "then = {}", quote(&next_word(next, &place)?));
    }
    if !step.with.is_empty() {
        let _ = writeln!(out, "\n[{table}.with]");
        for arg in &step.with {
            let value = match arg.value() {
                ArgValue::Literal(text) => text.clone(),
                ArgValue::Reference(reference) => format!("${{ {} }}", reference.text()),
                _ => {
                    return Err(problem(format!(
                        "{place}: `with.{}` has a source the short form has no key for yet",
                        arg.path()
                    )));
                }
            };
            let _ = writeln!(out, "{} = {}", key(arg.path()), quote(&value));
        }
    }
    Ok(())
}

fn key(name: &str) -> String {
    if !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        name.to_owned()
    } else {
        quote(name)
    }
}

/// The arms and the `otherwise` target: an `And` of no parts is the default case, and it is the last case (the reader puts it there).
fn split_otherwise<'a>(
    cases: &'a [Case],
    place: &str,
) -> Result<(&'a [Case], Option<&'a Next>), FlowProblem> {
    match cases.split_last() {
        Some((last, arms)) if matches!(&last.test, Test::And(parts) if parts.is_empty()) => {
            if arms
                .iter()
                .any(|c| matches!(&c.test, Test::And(p) if p.is_empty()))
            {
                return Err(problem(format!("{place}: two default cases")));
            }
            Ok((arms, Some(&last.then)))
        }
        _ => Ok((cases, None)),
    }
}

fn arm(case: &Case, table: &str, place: &str) -> Result<String, FlowProblem> {
    let when = match &case.test {
        Test::Answer { of, on } => format!(
            "{{ test = \"answer\", step = {}, equals = {} }}",
            quote(&of.to_string()),
            quote(on.word())
        ),
        Test::Field {
            of,
            field,
            compare: Compare::Equals(TypedValue::Whole(whole)),
            default: None,
        } => format!(
            "{{ test = \"field\", step = {}, field = {}, equals = {whole} }}",
            quote(&of.to_string()),
            quote(field.as_str())
        ),
        _ => {
            return Err(problem(format!(
                "{place}: this test (a comparison other than equals a whole number, a default, an `and`) is not in the short form yet"
            )));
        }
    };
    Ok(format!(
        "\n[[{table}.switch]]\nwhen = {when}\nthen = {}\n",
        quote(&next_word(&case.then, place)?)
    ))
}
