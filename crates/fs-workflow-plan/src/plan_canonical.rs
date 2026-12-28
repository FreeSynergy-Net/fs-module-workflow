//! The canonical bytes of a plan: what the digest of a workflow is made of.
//!
//! Pattern: Visitor-free Value Encoding – the typed parts write themselves (`fs_workflow::Canonical`); this file writes only what is the
//! runner's own: the plan and its steps, in one fixed order, so the same plan always gives the same bytes on every build. It replaces the
//! hash of the `Debug` text, which no build promised to keep. A change of this format changes every digest, so it is versioned: the first
//! bytes name the format.

use crate::{Canonical, CanonicalOut, Plan, TaskStep, UnknownKind};
use fs_core_value::CheckedName as _;

/// The format name written first; raise the number when anything below changes.
/// The name of the canonical format; any change of the written bytes raises it.
pub const PLAN_FORMAT: &str = "fs-workflow-plan/3";

impl Plan {
    /// The canonical bytes of this plan (see the module doc), or [`UnknownKind`] when a part is of a kind the format does not know (never a
    /// fallback text: such a plan gets no digest, so no run starts on it).
    ///
    /// # Errors
    /// [`UnknownKind`] as said above.
    pub fn canonical(&self) -> Result<Vec<u8>, UnknownKind> {
        let mut out = CanonicalOut::new();
        out.text(PLAN_FORMAT);
        out.text(self.name.as_str());
        for key in [
            &self.binding.program,
            &self.binding.kind,
            &self.binding.word,
            &self.binding.variant,
        ] {
            match key {
                Some(text) => {
                    out.tag(1);
                    out.text(text);
                }
                None => out.tag(0),
            }
        }
        out.count(self.steps.len());
        for step in &self.steps {
            step_bytes(&mut out, step);
        }
        out.finish()
    }
}

fn step_bytes(out: &mut CanonicalOut, step: &TaskStep) {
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
        arg.write(out);
    }
    out.count(step.body.len());
    for member in &step.body {
        out.text(member.as_str());
    }
    out.count(step.cases.len());
    for case in &step.cases {
        case.write(out);
    }
    match &step.set {
        Some(set) => {
            out.tag(1);
            set.write(out);
        }
        None => out.tag(0),
    }
    match &step.then {
        Some(next) => {
            out.tag(1);
            next.write(out);
        }
        None => out.tag(0),
    }
}
