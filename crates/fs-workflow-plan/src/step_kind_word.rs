//! Pattern: Value Object under the Layer Supertype `CheckedName` – the task key of a step, from a list that is DATA.

use fs_core_value::{CheckedName, ValueProblem};

/// The words of the format, one per line (`data/step-kinds.txt`).
const WORDS: &str = include_str!("../data/step-kinds.txt");

/// Pattern: Value Object – the word that says what a step does in the source format (`call`, `switch`, `do` ...): one of the task
/// keys of Serverless Workflow 1.0.3. A word outside the list is `NotInList`; the reader then keeps the whole step as a `Foreign`
/// part (`Step::kind_word` is `None`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StepKindWord(String);

impl StepKindWord {
    /// Every word of the shipped list, in file order.
    #[must_use]
    pub fn shipped() -> Vec<Self> {
        WORDS
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| Self(l.to_owned()))
            .collect()
    }
}

impl CheckedName for StepKindWord {
    fn parse(text: &str) -> Result<Self, ValueProblem> {
        if text.is_empty() {
            return Err(ValueProblem::Empty);
        }
        Self::shipped()
            .into_iter()
            .find(|w| w.0 == text)
            .ok_or(ValueProblem::NotInList)
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for StepKindWord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
