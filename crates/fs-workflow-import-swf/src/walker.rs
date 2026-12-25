//! Pattern: Walker – a thin walk over the ordered `serde_norway` value of one file. It reads only what the model SHOWS (name,
//! title, steps and their fields) and keeps every other part whole as a foreign part; `swf-core` is asked, never believed.

use std::fmt;

use fs_kernel_types::MultilineText;
use fs_kernel_types::WorkflowName;
use fs_kernel_types::{BasicValue, CheckedName, Text};
use fs_workflow::{Metadata, MetadataKey, MetadataValue, Shown, Workflow};
use serde_norway::{Mapping, Value};

use crate::FileReport;
use crate::check::SwfCheck;
use crate::foreign_part::foreign;
use crate::header::{first_line, inner_comment_count, leading_comments};
use crate::step_walk::read_step;

/// Why a file is refused as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WalkProblem {
    /// The bytes are no YAML, or no workflow (no `document` and `do`).
    NotWorkflow(String),
    /// `document.name` is missing or is not a workflow name.
    Name,
    /// A `do` entry is not `{id: task}` or its id does not read, or an id is used twice.
    BadStep,
    /// A raw step id holds a `.` (the dot only joins a flat id, so a raw one could collide with a nested step).
    DottedId,
    /// A part could not be held as text (which part).
    Text(&'static str),
}

impl fmt::Display for WalkProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWorkflow(why) => write!(f, "not a workflow: {why}"),
            Self::Name => f.write_str("document.name is missing or is not a workflow name"),
            Self::BadStep => f.write_str(
                "a `do` entry is not `{id: task}`, its id does not read, or the id is used twice",
            ),
            Self::DottedId => f.write_str(
                "a step id holds a `.` (the dot is only for the flat id of a nested step)",
            ),
            Self::Text(what) => write!(f, "{what} cannot be held as text"),
        }
    }
}

impl std::error::Error for WalkProblem {}

/// What walking one file gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walked {
    /// The workflow: steps in file order, every part without an object as foreign.
    pub workflow: Workflow,
    /// Counts and lines for the report.
    pub report: FileReport,
}

/// Pattern: Walker – reads one file's text into a [`Walked`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Walker;

impl Walker {
    /// Walks `text`; `file` is only the name shown in the report.
    ///
    /// # Errors
    /// [`WalkProblem`]: the file is refused as a whole (and named in the report); nothing is ever cut.
    pub fn walk(self, text: &str, file: &str) -> Result<Walked, WalkProblem> {
        Self::walk_value(&read_value(text)?, text, file)
    }

    /// [`Walker::walk`] with nested `do` bodies made FLAT first (ids by the rules of [`crate::flatten`]); what the walker keeps
    /// of every step is the flat step, so a runner reads a plan of ids only.
    ///
    /// # Errors
    /// As [`Walker::walk`]; a raw id with a `.` ([`WalkProblem::DottedId`]) or a flat id used twice ([`WalkProblem::BadStep`])
    /// refuses the file as a whole.
    pub fn walk_flat(self, text: &str, file: &str) -> Result<Walked, WalkProblem> {
        let mut value = read_value(text)?;
        if let Some(Value::Sequence(list)) = value.get_mut("do") {
            if crate::flatten::has_dotted_id(list) {
                return Err(WalkProblem::DottedId);
            }
            *list = crate::flatten::flatten(list);
        }
        Self::walk_value(&value, text, file)
    }

    fn walk_value(value: &Value, text: &str, file: &str) -> Result<Walked, WalkProblem> {
        let top = value
            .as_mapping()
            .ok_or_else(|| WalkProblem::NotWorkflow("the top is no mapping".into()))?;
        let document = top
            .get("document")
            .and_then(Value::as_mapping)
            .ok_or_else(|| WalkProblem::NotWorkflow("no `document`".into()))?;
        let list = top
            .get("do")
            .and_then(Value::as_sequence)
            .ok_or_else(|| WalkProblem::NotWorkflow("no `do` list".into()))?;
        let name = document
            .get("name")
            .and_then(Value::as_str)
            .and_then(|n| WorkflowName::parse(n).ok())
            .ok_or(WalkProblem::Name)?;
        let title_text = document
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or(name.as_str());
        let title = Text::parse(title_text).map_err(|_| WalkProblem::Text("title"))?;
        let mut workflow = Workflow::new(name, Shown::Imported(title));
        let mut left_out = Vec::new();

        let check = serde_json::to_value(value).map(|json| SwfCheck::file(&json));
        let parsed = check.as_ref().is_ok_and(|c| c.parsed);
        match &check {
            Ok(c) => {
                if let Some(why) = &c.error {
                    left_out.push(format!("swf-core cannot read this file: {why}"));
                }
                left_out.extend(
                    c.invalid
                        .iter()
                        .map(|i| format!("swf-core validation: {i}")),
                );
            }
            Err(e) => left_out.push(format!("swf-core cannot read this file: {e}")),
        }

        if let Some(block) = leading_comments(text) {
            workflow.foreign.push(foreign(&block, "comment")?);
            workflow.summary = first_line(&block)
                .and_then(|l| MultilineText::parse(&l).ok())
                .map(Shown::Imported);
        }
        workflow.metadata = read_metadata(document);
        let rest_of_document: Mapping = document
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), Some("name" | "title")))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !rest_of_document.is_empty() {
            workflow
                .foreign
                .push(part_of("document", &Value::Mapping(rest_of_document))?);
        }
        for (key, body) in top {
            if !matches!(key.as_str(), Some("document" | "do")) {
                workflow.foreign.push(part_of_key(key, body)?);
            }
        }
        for entry in list {
            let step = read_step(entry, &mut left_out)?;
            workflow.add_step(step).map_err(|_| WalkProblem::BadStep)?;
        }
        let inner = inner_comment_count(text);
        if inner > 0 {
            left_out.push(format!("{inner} comment line(s) inside the file are not kept (a YAML reader has no place for them)"));
        }
        let report = FileReport {
            file: file.to_owned(),
            steps: workflow.steps().len(),
            foreign: workflow.foreign_count(),
            left_out,
            swf_parsed: parsed,
        };
        Ok(Walked { workflow, report })
    }
}

fn read_value(text: &str) -> Result<Value, WalkProblem> {
    serde_norway::from_str(text).map_err(|e| WalkProblem::NotWorkflow(e.to_string()))
}

fn part_of(key: &str, body: &Value) -> Result<fs_workflow::Foreign, WalkProblem> {
    part_of_key(&Value::String(key.to_owned()), body)
}

fn part_of_key(key: &Value, body: &Value) -> Result<fs_workflow::Foreign, WalkProblem> {
    let mut one = Mapping::new();
    one.insert(key.clone(), body.clone());
    let yaml = serde_norway::to_string(&Value::Mapping(one))
        .map_err(|_| WalkProblem::Text("top-level key"))?;
    foreign(&yaml, "not-in-model")
}

/// The typed entries of `document.metadata`: a scalar under a checked key is typed; anything else is counted untyped (it stays in the
/// foreign `document` part, nothing is lost).
fn read_metadata(document: &Mapping) -> Metadata {
    let Some(entries) = document.get("metadata").and_then(Value::as_mapping) else {
        return Metadata::none();
    };
    let mut metadata = Metadata::none();
    for (key, value) in entries {
        let typed = key.as_str().and_then(MetadataKey::parse).zip(match value {
            Value::String(t) => Some(MetadataValue::Text(t.clone())),
            Value::Bool(b) => Some(MetadataValue::Flag(*b)),
            Value::Number(n) => n.as_i64().map(MetadataValue::Whole),
            _ => None,
        });
        metadata = match typed {
            Some((key, value)) => metadata.with(key, value),
            None => metadata.with_untyped_named(key.as_str().unwrap_or("<not a text>")),
        };
    }
    metadata
}
