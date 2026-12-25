//! The canonical bytes of a plan: what the digest of a workflow is made of.
//!
//! Pattern: Visitor-free Value Encoding – every part of a plan writes itself as tagged, length-prefixed bytes in one fixed order, so the
//! same plan always gives the same bytes on every build, and two plans that differ in any part give different bytes (a text never
//! runs into the next one: each is written with its length). It replaces the hash of the `Debug` text, which no build promised to
//! keep. A change of this format changes every digest, so it is versioned: the first bytes name the format.

use fs_kernel_decision::Answer;
use fs_kernel_types::CheckedName as _;
use fs_workflow::{ArgValue, Case, Compare, MetadataValue, Next, SetValue, Test};

use crate::task_step::{Plan, TaskStep};

/// The format name written first; raise the number when anything below changes.
const FORMAT: &str = "fs-workflow-plan/1";

/// A plan that has no canonical bytes: it holds a metadata value of a kind this format does not know. The digest is refused, so no run
/// starts on it; the bytes are never made from a fallback text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownKind;

impl std::fmt::Display for UnknownKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the plan holds a metadata value of a kind the plan format does not know")
    }
}

impl std::error::Error for UnknownKind {}

/// A byte writer with the three shapes the format needs; `unknown` is set when a value of an unknown kind was met.
struct Out {
    bytes: Vec<u8>,
    unknown: bool,
}

impl Out {
    fn tag(&mut self, tag: u8) {
        self.bytes.push(tag);
    }

    fn text(&mut self, text: &str) {
        self.bytes
            .extend_from_slice(&(text.len() as u64).to_be_bytes());
        self.bytes.extend_from_slice(text.as_bytes());
    }

    fn count(&mut self, count: usize) {
        self.bytes.extend_from_slice(&(count as u64).to_be_bytes());
    }
}

impl Plan {
    /// The canonical bytes of this plan (see the module doc), or [`UnknownKind`] when a metadata value is of a kind the format does not
    /// know (never a fallback text: such a plan gets no digest, so no run starts on it).
    ///
    /// # Errors
    /// [`UnknownKind`] as said above.
    pub fn canonical(&self) -> Result<Vec<u8>, UnknownKind> {
        let mut out = Out {
            bytes: Vec::new(),
            unknown: false,
        };
        out.text(FORMAT);
        out.text(self.name.as_str());
        out.count(self.steps.len());
        for step in &self.steps {
            step_bytes(&mut out, step);
        }
        if out.unknown {
            return Err(UnknownKind);
        }
        Ok(out.bytes)
    }
}

fn step_bytes(out: &mut Out, step: &TaskStep) {
    out.text(step.id.as_str());
    out.text(step.key.as_str());
    match &step.call {
        Some(call) => {
            out.tag(1);
            out.text(&call.to_string());
        }
        None => out.tag(0),
    }
    out.count(step.with.len());
    for arg in &step.with {
        out.text(arg.path());
        // a literal and a reference that print the same must still differ; a kind this format does not know fails closed (the plan
        // format is raised first), like an unknown metadata kind
        match arg.value() {
            ArgValue::Literal(text) => {
                out.tag(1);
                out.text(text);
            }
            // an input reference
            ArgValue::Input(_) => {
                out.tag(2);
                out.text(&arg.shown());
            }
            // the typed result of an earlier step
            ArgValue::Context(_) => {
                out.tag(3);
                out.text(&arg.shown());
            }
            _ => out.unknown = true,
        }
    }
    out.count(step.body.len());
    for member in &step.body {
        out.text(member.as_str());
    }
    out.count(step.cases.len());
    for case in &step.cases {
        case_bytes(out, case);
    }
    match &step.set {
        Some(set) => {
            out.tag(1);
            out.text(set.field.as_str());
            match &set.value {
                SetValue::Literal(value) => {
                    out.tag(1);
                    value_bytes(out, value);
                }
                SetValue::Context(reference) => {
                    out.tag(2);
                    out.text(reference.step().as_str());
                    out.text(reference.field().as_str());
                }
            }
        }
        None => out.tag(0),
    }
    match &step.then {
        Some(next) => {
            out.tag(1);
            next_bytes(out, next);
        }
        None => out.tag(0),
    }
}

fn case_bytes(out: &mut Out, case: &Case) {
    test_bytes(out, &case.test);
    next_bytes(out, &case.then);
}

fn next_bytes(out: &mut Out, next: &Next) {
    match next {
        Next::Continue => out.tag(0),
        Next::Goto(step) => {
            out.tag(1);
            out.text(step.as_str());
        }
        Next::End => out.tag(2),
    }
}

fn test_bytes(out: &mut Out, test: &Test) {
    match test {
        Test::Answer { of, on } => {
            out.tag(1);
            out.text(of.as_str());
            out.tag(match on {
                Answer::Yes => 1,
                Answer::No => 2,
                Answer::Open => 3,
            });
        }
        Test::Field {
            of,
            field,
            compare,
            default,
        } => {
            out.tag(2);
            out.text(of.as_str());
            out.text(field.as_str());
            match compare {
                Compare::Equals(value) => {
                    out.tag(1);
                    value_bytes(out, value);
                }
                Compare::NotEquals(value) => {
                    out.tag(2);
                    value_bytes(out, value);
                }
                Compare::AtLeast(least) => {
                    out.tag(3);
                    out.bytes.extend_from_slice(&least.to_be_bytes());
                }
            }
            match default {
                Some(value) => {
                    out.tag(1);
                    value_bytes(out, value);
                }
                None => out.tag(0),
            }
        }
        Test::And(parts) => {
            out.tag(3);
            out.count(parts.len());
            for part in parts {
                test_bytes(out, part);
            }
        }
    }
}

fn value_bytes(out: &mut Out, value: &MetadataValue) {
    match value {
        MetadataValue::Text(text) => {
            out.tag(1);
            out.text(text);
        }
        MetadataValue::Whole(whole) => {
            out.tag(2);
            out.bytes.extend_from_slice(&whole.to_be_bytes());
        }
        MetadataValue::Flag(flag) => {
            out.tag(3);
            out.tag(u8::from(*flag));
        }
        // the type is open for new kinds (`#[non_exhaustive]`): a kind met here that is not written above makes the whole plan
        // refuse its bytes. The head that adds a kind to `MetadataValue` writes it above and raises FORMAT in the same go.
        _ => out.unknown = true,
    }
}
