//! Pattern: Adapter (the one edge between the decision type and the words of the file format) – what a `switch` test compares.
//!
//! A decision call answers with the decision type of the kernel; a flow file names `yes`, `no` or `open` ([`StepAnswer`]). Every comparison
//! of the two goes through [`step_answer`], so there is one place that says what a decision is read as.

use fs_kernel_decision::Answer;
use fs_workflow::StepAnswer;

/// The word of the file format a decision is read as.
#[must_use]
pub fn step_answer(answer: Answer) -> StepAnswer {
    match answer {
        Answer::Yes => StepAnswer::Yes,
        Answer::No => StepAnswer::No,
        Answer::Open => StepAnswer::Open,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_decision_reads_as_one_word() {
        assert_eq!(step_answer(Answer::Yes), StepAnswer::Yes);
        assert_eq!(step_answer(Answer::No), StepAnswer::No);
        assert_eq!(step_answer(Answer::Open), StepAnswer::Open);
    }
}
