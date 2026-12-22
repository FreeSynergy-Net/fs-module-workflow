//! Pattern: Value Object (a closed set, matched in exactly one place) – who does a step: a person, an AI or a machine.
//!
//! Deviation from the released actor kinds: `fs_actor_kinds::ActorKindKey` has `person()` and `ai()` but NO key for "machine"
//! (card in `CHECKLIST.md`). Until it has, the three words stay a closed set here; the match over it is this file and no other.

use fs_actor_kinds::ActorKindKey;
use fs_kernel_types::TypeProblem;

/// Who does a step (the value of `freesynergy.net:actor` of the source: `human`, `ai`, `machine`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StepActor {
    /// A person (the source says `human`).
    Person,
    /// An AI.
    Ai,
    /// A machine: a script or a program, no decision of its own.
    Machine,
}

impl StepActor {
    /// The actor of the word `marker` as the source writes it.
    ///
    /// # Errors
    /// `Empty`, or `NotInList` for a word that names none of the three.
    pub fn from_marker(marker: &str) -> Result<Self, TypeProblem> {
        match marker {
            "" => Err(TypeProblem::Empty),
            "human" => Ok(Self::Person),
            "ai" => Ok(Self::Ai),
            "machine" => Ok(Self::Machine),
            _ => Err(TypeProblem::NotInList),
        }
    }

    /// The word of the source (edge only: export, column).
    #[must_use]
    pub fn marker(self) -> &'static str {
        match self {
            Self::Person => "human",
            Self::Ai => "ai",
            Self::Machine => "machine",
        }
    }

    /// The released actor kind this actor is, or `None` for the machine (no released key yet).
    #[must_use]
    pub fn kind_key(self) -> Option<ActorKindKey> {
        match self {
            Self::Person => Some(ActorKindKey::person()),
            Self::Ai => Some(ActorKindKey::ai()),
            Self::Machine => None,
        }
    }
}
