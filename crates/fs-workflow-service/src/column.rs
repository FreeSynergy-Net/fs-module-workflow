//! The column a step stands in on the board of one workflow: person, AI, machine, or other.
//!
//! Pattern: Value Object + Strategy-by-data - the ONE place that turns the actor of a step into a column (a `match` over the
//! small CLOSED set the file format knows). A step whose actor is unknown goes to the visible column `other`, never dropped.

use fs_workflow::{Step, StepActor};

/// The column of a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Column {
    /// Done by a person.
    Person,
    /// Done by an AI.
    Ai,
    /// Done by a machine (no released actor-kind key yet: mapped by the text of the file).
    Machine,
    /// The file names no known actor.
    Other,
}

impl Column {
    /// The columns, in the order they are drawn.
    pub const ALL: [Self; 4] = [Self::Person, Self::Ai, Self::Machine, Self::Other];

    /// The column of `step`.
    #[must_use]
    pub fn of(step: &Step) -> Self {
        match step.actor {
            Some(StepActor::Person) => Self::Person,
            Some(StepActor::Ai) => Self::Ai,
            Some(StepActor::Machine) => Self::Machine,
            None => Self::Other,
        }
    }

    /// The id of the column on the wire.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Ai => "ai",
            Self::Machine => "machine",
            Self::Other => "other",
        }
    }

    /// The word of the label of the column (`texts/*.mf2`).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Person => "step.column.person",
            Self::Ai => "step.column.ai",
            Self::Machine => "step.column.machine",
            Self::Other => "step.column.other",
        }
    }
}

#[cfg(test)]
mod tests {
    use fs_kernel_types::CheckedName as _;
    use fs_workflow::{Step, StepActor, StepId};

    use super::Column;

    fn step(actor: Option<StepActor>) -> Step {
        let mut step = Step::new(StepId::parse("x").unwrap());
        step.actor = actor;
        step
    }

    /// A step with no known actor is never dropped: it has the visible column `other`.
    #[test]
    fn an_unknown_actor_goes_to_other() {
        assert_eq!(Column::of(&step(None)), Column::Other);
        assert_eq!(Column::of(&step(Some(StepActor::Machine))), Column::Machine);
        assert_eq!(Column::of(&step(Some(StepActor::Ai))), Column::Ai);
        assert_eq!(Column::of(&step(Some(StepActor::Person))), Column::Person);
    }

    #[test]
    fn every_column_has_its_own_key_and_word() {
        let keys: std::collections::BTreeSet<_> = Column::ALL.iter().map(|c| c.key()).collect();
        let words: std::collections::BTreeSet<_> = Column::ALL.iter().map(|c| c.label()).collect();
        assert_eq!((keys.len(), words.len()), (4, 4));
    }
}
