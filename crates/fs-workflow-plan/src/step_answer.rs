//! Pattern: Value Object (closed set of three, the words of the FILE format) – the answer a `switch` test of a flow file names.
//!
//! The flow files say `yes`, `no` or `open`. That is the vocabulary of the format and of this crate; it is not the decision type of the door
//! (which has more values and carries a coded reason). The runner converts a decision to one of these words at its one edge.

/// The answer a `switch` test names: `yes`, `no` or `open`. A closed set: a fourth word would be another file format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepAnswer {
    /// Fulfilled.
    Yes,
    /// Refused.
    No,
    /// Not decided yet.
    Open,
}

impl StepAnswer {
    /// Every word, in the order of the format.
    pub const ALL: [Self; 3] = [Self::Yes, Self::No, Self::Open];

    /// The answer a file word names; `None` for any other text.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "yes" => Some(Self::Yes),
            "no" => Some(Self::No),
            "open" => Some(Self::Open),
            _ => None,
        }
    }

    /// The word of the file format.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Open => "open",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StepAnswer;

    #[test]
    fn every_word_reads_back_and_no_other_word_reads() {
        for answer in StepAnswer::ALL {
            assert_eq!(StepAnswer::parse(answer.word()), Some(answer));
        }
        for other in ["", "Yes", "maybe", "nothing", "not-yet"] {
            assert_eq!(StepAnswer::parse(other), None, "{other}");
        }
    }
}
