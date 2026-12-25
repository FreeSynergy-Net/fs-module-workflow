//! Pattern: Builder – the short TOML form of a process flow into a [`Plan`]. Floors: unknown keys are refused, exactly one action key
//! per step, ids are unique, every `then` names a step or `end`, no expression string (a `when` is a typed table).

use std::collections::BTreeSet;
use std::fmt;

use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow::Arg;
use fs_workflow::MetadataValue;
use fs_workflow::StepAnswer;
use fs_workflow::{CallRef, StepId};
use fs_workflow::{Case, Compare, FieldName, Next, Test};
use fs_workflow_run::{Plan, PlanBinding, ShippedVersion, TaskStep};
use toml::{Table, Value};

// `version` is a header fact of the file (the shipped version, carried beside the plan in [`Flow`], never part of the plan bytes); `for` (the program), `kind` (the object kind), `word` and `variant` are the BINDING of a
// flow and are carried into the plan (`Plan::binding`), so a flow read from this form binds and digests like the same flow read from YAML.
const WORKFLOW_KEYS: [&str; 7] = [
    "name", "profile", "version", "for", "kind", "word", "variant",
];
// The keys of a step of the profile `data` (a shipped workflow file): floor 2, a file never says who does a step or behind which gate.
const DATA_STEP_KEYS: [&str; 6] = ["id", "call", "with", "switch", "otherwise", "then"];
// The profile `process` (a flow of the pipes) may describe `actor` and `gate` of a step; they are descriptions, never a permit.
const PROCESS_STEP_KEYS: [&str; 8] = [
    "id",
    "call",
    "with",
    "switch",
    "otherwise",
    "then",
    "actor",
    "gate",
];
const ARM_KEYS: [&str; 2] = ["when", "then"];
const WHEN_KEYS: [&str; 4] = ["test", "step", "field", "equals"];

/// Where a flow file comes from: the reader accepts the binding key `for` (it names a PROGRAM) only from the package host's install of
/// the package that ships the file. Any other reading (a person's own import, a plain folder read, a tool) refuses a file that writes
/// `for`, so a file can never claim a program outside the install.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The package host's install of the package that ships the file.
    PackageHost,
    /// Every other reading.
    Other,
}

/// A flow file as read: the plan the runner runs and the header facts of the file that are not part of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    /// The plan.
    pub plan: Plan,
    /// The version the file says (`[workflow] version`), when it says one.
    pub version: Option<ShippedVersion>,
}

impl Flow {
    /// A flow of `plan` with no header facts.
    #[must_use]
    pub fn of(plan: Plan) -> Self {
        Self {
            plan,
            version: None,
        }
    }
}

/// Why a flow file is refused (the sentence names the place).
#[derive(Debug, PartialEq, Eq)]
pub struct FlowProblem(String);

impl fmt::Display for FlowProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FlowProblem {}

pub(crate) fn problem(text: impl Into<String>) -> FlowProblem {
    FlowProblem(text.into())
}

pub(crate) fn only_keys(table: &Table, allowed: &[&str], place: &str) -> Result<(), FlowProblem> {
    match table.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(key) => Err(problem(format!("{place}: unknown key `{key}`"))),
        None => Ok(()),
    }
}

fn text<'a>(table: &'a Table, key: &str, place: &str) -> Result<&'a str, FlowProblem> {
    table
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| problem(format!("{place}: `{key}` must be a text")))
}

fn next_of(word: &str, ids: &BTreeSet<String>, place: &str) -> Result<Next, FlowProblem> {
    if word == "end" {
        return Ok(Next::End);
    }
    if !ids.contains(word) {
        return Err(problem(format!(
            "{place}: `{word}` is no step of this flow"
        )));
    }
    let id = StepId::parse(word).map_err(|_| problem(format!("{place}: bad step id `{word}`")))?;
    Ok(Next::Goto(id))
}

fn answer_of(word: &str, place: &str) -> Result<StepAnswer, FlowProblem> {
    StepAnswer::parse(word)
        .ok_or_else(|| problem(format!("{place}: `{word}` is not yes, no or open")))
}

fn arm(raw: &Value, ids: &BTreeSet<String>, place: &str) -> Result<Case, FlowProblem> {
    let table = raw
        .as_table()
        .ok_or_else(|| problem(format!("{place}: an arm must be a table")))?;
    only_keys(table, &ARM_KEYS, place)?;
    let when = table.get("when").and_then(Value::as_table).ok_or_else(|| {
        problem(format!(
            "{place}: an arm needs a typed `when` table (a forgotten `when` is an error)"
        ))
    })?;
    only_keys(when, &WHEN_KEYS, place)?;
    let of = text(when, "step", place)?;
    let of = StepId::parse(of).map_err(|_| problem(format!("{place}: bad step id `{of}`")))?;
    let test = match text(when, "test", place)? {
        "answer" => Test::Answer {
            of,
            on: answer_of(text(when, "equals", place)?, place)?,
        },
        "field" => {
            let field = text(when, "field", place)?;
            let field = FieldName::parse(field)
                .ok_or_else(|| problem(format!("{place}: bad field name `{field}`")))?;
            let whole = when
                .get("equals")
                .and_then(Value::as_integer)
                .ok_or_else(|| {
                    problem(format!(
                        "{place}: `equals` of a field test must be a whole number"
                    ))
                })?;
            Test::Field {
                of,
                field,
                compare: Compare::Equals(MetadataValue::Whole(whole)),
                default: None,
            }
        }
        other => {
            return Err(problem(format!(
                "{place}: the test `{other}` does not exist (answer, field)"
            )));
        }
    };
    let then = next_of(text(table, "then", place)?, ids, place)?;
    Ok(Case { test, then })
}

fn step(raw: &Value, ids: &BTreeSet<String>, keys: &[&str]) -> Result<TaskStep, FlowProblem> {
    let table = raw
        .as_table()
        .ok_or_else(|| problem("a step must be a table"))?;
    let name = text(table, "id", "a step")?;
    let place = format!("step `{name}`");
    only_keys(table, keys, &place)?;
    for key in ["actor", "gate"] {
        if table.contains_key(key) {
            text(table, key, &place)?;
        }
    }
    let id = StepId::parse(name).map_err(|_| problem(format!("{place}: bad id")))?;
    let actions = ["call", "switch"]
        .iter()
        .filter(|k| table.contains_key(**k))
        .count();
    if actions != 1 {
        return Err(problem(format!(
            "{place}: exactly one action key (call or switch) is needed"
        )));
    }
    let then = table
        .get("then")
        .map(|_| text(table, "then", &place).and_then(|w| next_of(w, ids, &place)))
        .transpose()?;
    if table.contains_key("call") && table.contains_key("otherwise") {
        return Err(problem(format!(
            "{place}: `otherwise` belongs to a `switch` step, not to a `call`"
        )));
    }
    let made = if table.contains_key("call") {
        let call = CallRef::parse(text(table, "call", &place)?).map_err(|_| {
            problem(format!(
                "{place}: `call` must read function:version@namespace"
            ))
        })?;
        let mut with = Vec::new();
        if let Some(given) = table.get("with") {
            let given = given
                .as_table()
                .ok_or_else(|| problem(format!("{place}: `with` must be a table")))?;
            for (key, value) in given {
                let value = value
                    .as_str()
                    .ok_or_else(|| problem(format!("{place}: `with.{key}` must be a text")))?;
                if value.contains("${") {
                    return Err(problem(format!(
                        "{place}: `with.{key}` holds `${{`: a reference is not read from the short form yet"
                    )));
                }
                with.push(Arg::literal(key, value));
            }
        }
        TaskStep::call_with(id, call, with)
    } else {
        let arms = table
            .get("switch")
            .and_then(Value::as_array)
            .ok_or_else(|| problem(format!("{place}: `switch` must be an array of arms")))?;
        let mut cases = arms
            .iter()
            .map(|a| arm(a, ids, &place))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(other) = table.get("otherwise") {
            let word = other
                .as_str()
                .ok_or_else(|| problem(format!("{place}: `otherwise` must be a text")))?;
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

/// Reads a process flow into the plan the runner runs and the header facts of the file; `origin` says who reads (see [`Origin`]).
///
/// # Errors
/// [`FlowProblem`]: a `for` key read under [`Origin::Other`], a `version` that is no version, not TOML, an unknown key, a profile other than `data` or `process`, a key the profile does not know (`actor`, `gate` in `data`), a missing or doubled action key, a duplicate or unknown
/// step id, an arm without a typed `when`, a `call` that is no `function:version@namespace`.
pub fn read_flow(source: &str, origin: Origin) -> Result<Flow, FlowProblem> {
    if source.len() as u64 > fs_workflow_import_swf::FILE_LIMIT_BYTES {
        return Err(problem("the file is larger than the limit of a flow file"));
    }
    let doc: Table = source
        .parse()
        .map_err(|e| problem(format!("not TOML: {e}")))?;
    only_keys(&doc, &["workflow", "step"], "the file")?;
    let head = doc
        .get("workflow")
        .and_then(Value::as_table)
        .ok_or_else(|| problem("[workflow] is missing"))?;
    only_keys(head, &WORKFLOW_KEYS, "[workflow]")?;
    let version = head
        .contains_key("version")
        .then(|| text(head, "version", "[workflow]"))
        .transpose()?
        .map(|word| {
            ShippedVersion::parse(word)
                .map_err(|_| problem(format!("[workflow]: `version` `{word}` is no version")))
        })
        .transpose()?;
    if origin == Origin::Other && head.contains_key("for") {
        return Err(problem(
            "[workflow]: `for` names a program and is read only on the package host's install of the package that ships the file",
        ));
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
    let keys: &[&str] = match text(head, "profile", "[workflow]")? {
        "data" => &DATA_STEP_KEYS,
        "process" => &PROCESS_STEP_KEYS,
        other => {
            return Err(problem(format!(
                "[workflow]: the profile `{other}` does not exist (data, process)"
            )));
        }
    };
    let name = WorkflowName::parse(text(head, "name", "[workflow]")?)
        .map_err(|_| problem("[workflow]: bad name"))?;
    let raw = doc
        .get("step")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| problem("the flow has no [[step]]"))?;
    let mut ids = BTreeSet::new();
    for each in raw {
        let id = each
            .as_table()
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .ok_or_else(|| problem("a step needs an `id`"))?;
        if !ids.insert(id.to_owned()) {
            return Err(problem(format!("step `{id}` is there twice")));
        }
    }
    let steps = raw
        .iter()
        .map(|each| step(each, &ids, keys))
        .collect::<Result<Vec<_>, _>>()?;
    let mut plan = Plan::new(name, steps);
    plan.binding = binding;
    Ok(Flow { plan, version })
}
