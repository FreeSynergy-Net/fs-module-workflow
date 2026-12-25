//! Pattern: Value Object (a closed set, matched in exactly one place) – whether a step is objective or subjective.
//!
//! An OBJECTIVE step has one right answer a machine can check (a call that worked or not); a SUBJECTIVE step is a judgement of a person or
//! an AI (a confirmation, a review). The source writes it as the step-level `freesynergy.net:kind` (`objective` or `subjective`); the
//! typed field is `task_kind` and is the only place a reader looks, so the document-level key `kind` (the object kind) never meets it.

use fs_kernel_types::TypeProblem;

/// Whether a step is objective or subjective (the value of the step-level `freesynergy.net:kind` of the source).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TaskKind {
    /// A machine can check the result.
    Objective,
    /// A person or an AI judges the result.
    Subjective,
}

impl TaskKind {
    /// The kind of the word `word` as the source writes it.
    ///
    /// # Errors
    /// `Empty`, or `NotInList` for a word that names neither of the two.
    pub fn parse(word: &str) -> Result<Self, TypeProblem> {
        match word {
            "" => Err(TypeProblem::Empty),
            "objective" => Ok(Self::Objective),
            "subjective" => Ok(Self::Subjective),
            _ => Err(TypeProblem::NotInList),
        }
    }

    /// The word of the source (edge only: export, column).
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Objective => "objective",
            Self::Subjective => "subjective",
        }
    }
}
