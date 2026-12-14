//! Pattern: Specification (a CHECK, never the model) – what `swf-core` says about a file and about each task, and which keys it
//! drops when it reads them. Its answers become report lines and the reason of a foreign part; the walker keeps everything.
//!
//! Why not the model: `swf-core` `=1.0.0-alpha14` drops `run.input` (our files write the input beside `workflow`, 55 times, which is off-spec: the spec has `run.workflow.input`) and refuses two of our spellings
//! (`do` inside `for`, `run.script` as a bare string). Those keys are named here; nothing of them is lost.

use serde_json::Value;
use swf_core::models::task::TaskDefinition;
use swf_core::models::workflow::WorkflowDefinition;

/// The verdict of `swf-core` on a whole file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileCheck {
    /// The file reads as a `WorkflowDefinition`.
    pub parsed: bool,
    /// Why not, one line.
    pub error: Option<String>,
    /// What `validate_workflow` found, one line each (only when `parsed`).
    pub invalid: Vec<String>,
}

/// The verdict of `swf-core` on one task (the body of a step).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepCheck {
    /// Why the task is refused, one line; `None` = it reads.
    pub rejected: Option<String>,
    /// Paths (inside the task) of keys it read and then did not keep.
    pub dropped: Vec<String>,
}

/// Pattern: Specification – the `swf-core` check, as functions of a value.
#[derive(Clone, Copy, Debug)]
pub struct SwfCheck;

impl SwfCheck {
    /// Parses `raw` as a whole workflow and validates it.
    #[must_use]
    pub fn file(raw: &Value) -> FileCheck {
        match serde_json::from_value::<WorkflowDefinition>(raw.clone()) {
            Ok(workflow) => {
                let report = swf_core::validation::validate_workflow(&workflow);
                FileCheck {
                    parsed: true,
                    error: None,
                    invalid: report.errors.iter().map(|e| format!("{e:?}")).collect(),
                }
            }
            Err(e) => FileCheck {
                parsed: false,
                error: Some(e.to_string()),
                invalid: Vec::new(),
            },
        }
    }

    /// Parses one task body and lists the keys the parse dropped.
    #[must_use]
    pub fn task(raw: &Value) -> StepCheck {
        match serde_json::from_value::<TaskDefinition>(raw.clone()) {
            Ok(task) => {
                let mut dropped = Vec::new();
                if let Ok(back) = serde_json::to_value(&task) {
                    dropped_keys(raw, &back, "", &mut dropped);
                }
                StepCheck {
                    rejected: None,
                    dropped,
                }
            }
            Err(e) => StepCheck {
                rejected: Some(e.to_string()),
                dropped: Vec::new(),
            },
        }
    }
}

/// Keys present in `raw` and missing in `back`, as `/a/b` paths. Added defaults are not looked at.
fn dropped_keys(raw: &Value, back: &Value, path: &str, into: &mut Vec<String>) {
    match (raw, back) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in a {
                let here = format!("{path}/{key}");
                match b.get(key) {
                    Some(other) => dropped_keys(value, other, &here, into),
                    None => into.push(here),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                dropped_keys(x, y, &format!("{path}/{i}"), into);
            }
        }
        _ => {}
    }
}
