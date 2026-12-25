//! Pattern: Builder (the inverse of [`crate::short_toml::read_flow`]) – a [`Flow`] (a plan and its header facts) as the short TOML text.
//!
//! One canonical text per flow: the same flow always gives the same bytes, and `read_flow(write_flow(flow))` is the flow again (the
//! round-trip rows in `tests/round_trip.rs`). The text is written by hand with a fixed key order, so comments the caller hands in
//! stay where they are put (a comment is content: the leading lines are kept as `#` lines, never dropped). A shape the short form
//! cannot say yet is refused with a sentence (the key table of the reader grows first, then this writer follows).

use std::fmt::Write as _;

use fs_kernel_types::CheckedName as _;
use fs_workflow::MetadataValue;
use fs_workflow::{Case, Compare, Next, Test};
use fs_workflow_run::TaskStep;

use crate::flow::Flow;
use crate::short_toml::{FlowProblem, problem};

/// The profile of a flow file (the words of `[workflow] profile`): `data` for a shipped flow, `process` for a flow of the pipes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// A shipped workflow file: no actor, no gate.
    Data,
    /// A flow of the pipes: it may describe actor and gate.
    Process,
}

impl Profile {
    /// The word of the file.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Data => "data",
            Self::Process => "process",
        }
    }
}

// The keys this writer emits (the same words as the reader; the shared key table of the reader replaces these lines when it exists).
const K_WORKFLOW: &str = "workflow";
const K_STEP: &str = "step";

/// The flow (its plan and its header facts) as short TOML text of the given `profile` (`data` or `process`); `comments` come first, one
/// `#` line each.
///
/// # Errors
/// [`FlowProblem`]: a step kind, an argument source, a test or a `then` that the short form has no key for yet.
pub fn write_flow(flow: &Flow, profile: Profile, comments: &[&str]) -> Result<String, FlowProblem> {
    let plan = &flow.plan;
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
    let _ = writeln!(out, "[{K_WORKFLOW}]");
    let _ = writeln!(out, "name = {}", quote(plan.name.as_str()));
    let _ = writeln!(out, "profile = {}", quote(profile.word()));
    if let Some(version) = &flow.version {
        let _ = writeln!(out, "version = {}", quote(version.as_str()));
    }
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
        write_step(step, &mut out)?;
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

fn write_step(step: &TaskStep, out: &mut String) -> Result<(), FlowProblem> {
    let place = format!("step `{}`", step.id);
    let _ = writeln!(out, "[[{K_STEP}]]");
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
                out.push_str(&arm(case, &place)?);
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
        let _ = writeln!(out, "\n[{K_STEP}.with]");
        for arg in &step.with {
            // the type decides: only a literal has text; an input or context reference has no key in the short form yet
            let value = arg.literal_text().ok_or_else(|| {
                problem(format!(
                    "{place}: `with.{}` reads a reference, which the short form has no key for yet",
                    arg.path()
                ))
            })?;
            let _ = writeln!(out, "{} = {}", key(arg.path()), quote(value));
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

fn arm(case: &Case, place: &str) -> Result<String, FlowProblem> {
    let when = match &case.test {
        Test::Answer { of, on } => {
            let word = on.word();
            format!(
                "{{ test = \"answer\", step = {}, equals = {} }}",
                quote(&of.to_string()),
                quote(word)
            )
        }
        Test::Field {
            of,
            field,
            compare: Compare::Equals(MetadataValue::Whole(whole)),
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
        "\n[[{K_STEP}.switch]]\nwhen = {when}\nthen = {}\n",
        quote(&next_word(&case.then, place)?)
    ))
}
