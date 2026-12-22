//! Pattern: Layered Record (the PROFILE shape of §7a.11 as a small additive adapter) – a workflow record is the SHIPPED parent plus
//! the person's own layer; the resolved workflow reads OWN WINS over shipped, field by field (inherit / own / empty).
//!
//! The profile base is not reusable here yet (card, CHECKLIST): `fs_kernel_types::profile` is unreleased, `fs-settings` keeps a stand-in
//! (`ProfileSet`, settings-only, heavy), and `ProfileSubject::shipped` is the permit-floor rule (SHIPPED WINS). This type is the
//! smallest piece that is missing: one parent, one own layer, own wins. It holds no rights and never writes anywhere.

use fs_kernel_types::WorkflowName;
use fs_kernel_types::{CheckedName, MultilineText, Text, TypeProblem};
use fs_workflow::{Shown, Step, Workflow};

/// The longest shipped version, in bytes.
pub const SHIPPED_VERSION_MAX: usize = 64;

/// Pattern: Value Object under `CheckedName` – the version a shipped workflow file says (`document.version`), as written.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShippedVersion(String);

impl CheckedName for ShippedVersion {
    fn parse(text: &str) -> Result<Self, TypeProblem> {
        if text.is_empty() {
            return Err(TypeProblem::Empty);
        }
        if text.len() > SHIPPED_VERSION_MAX {
            return Err(TypeProblem::TooLong);
        }
        if text.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(TypeProblem::Character);
        }
        Ok(Self(text.to_owned()))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ShippedVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The shipped record of one workflow: the PARENT layer (§7a.11). Refreshed on every new shipped version, read-only for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShippedLayer {
    /// The workflow as shipped (`foreignCount` read-only, `body` reserved and empty).
    pub workflow: Workflow,
    /// The version the file says, when it says one.
    pub version: Option<ShippedVersion>,
}

/// Pattern: Value Object – the person's own layer on top of a shipped record. `None` = inherit the shipped value; `Some` = own.
/// `foreignCount` and `body` have no place here on purpose: they stay the shipped ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnLayer {
    /// Own title.
    pub title: Option<Shown<Text>>,
    /// Own summary.
    pub summary: Option<Shown<MultilineText>>,
    /// Own old names.
    pub aliases: Option<Vec<WorkflowName>>,
    /// Own steps (all of them: a list is one value, never merged step by step).
    pub steps: Option<Vec<Step>>,
}

impl OwnLayer {
    /// The empty layer: everything is the shipped value.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Whether nothing is own (the record shows the shipped workflow as it is).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Pattern: Layered Record – the shipped parent and the own layer of one workflow name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowRecord {
    /// The shipped parent.
    pub parent: ShippedLayer,
    /// The own layer (empty when the person changed nothing).
    pub own: OwnLayer,
}

impl WorkflowRecord {
    /// A record with a shipped parent and no own layer.
    #[must_use]
    pub fn shipped(parent: ShippedLayer) -> Self {
        Self {
            parent,
            own: OwnLayer::empty(),
        }
    }

    /// The workflow a reader sees: every field the own layer holds wins, the rest is the shipped one; the foreign parts of the
    /// workflow itself and the body stay the shipped ones.
    #[must_use]
    pub fn resolve(&self) -> Workflow {
        let shipped = &self.parent.workflow;
        let own = &self.own;
        let mut workflow = Workflow::new(
            shipped.name().clone(),
            own.title.clone().unwrap_or_else(|| shipped.title.clone()),
        );
        workflow.summary = own.summary.clone().or_else(|| shipped.summary.clone());
        workflow.aliases = own
            .aliases
            .clone()
            .unwrap_or_else(|| shipped.aliases.clone());
        workflow.foreign.clone_from(&shipped.foreign);
        // The typed document metadata is the shipped one too: the binding (`for`, `word`) and the profile a workflow asks for must
        // survive the resolve, or a stored workflow would run under the shipped DEFAULT profile (fail open).
        workflow.metadata.clone_from(&shipped.metadata);
        let steps = own.steps.as_deref().unwrap_or_else(|| shipped.steps());
        for step in steps {
            // A list that was unique when it was made stays unique; a clash keeps the first step (the list is the person's one value).
            let _ = workflow.add_step(step.clone());
        }
        workflow
    }
}
