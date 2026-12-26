//! Pattern: Adapter – the table's answers as `fs-command-answer/1` bodies.

use fs_core_command::{AnswerValue, CodeWord, CommandAnswer, Refusal, RefusalCode, encode_answer};
use fs_core_connector::Answer;
use fs_core_value::BasicType;
use fs_workflow_programs::{Answer as TableAnswer, Reason};

/// The refusal code of a call from any seat but the package host's.
pub const NOT_YOUR_SEAT: &str = "not-your-seat";

/// The refusal code of a call that does not read.
pub const BAD_CALL: &str = "bad-call";

/// The answer of a table call.
pub fn of_table(answer: TableAnswer) -> Answer {
    match answer {
        TableAnswer::Accepted => AnswerValue::new(BasicType::Text, "accepted")
            .map_or(Answer::Refused("answer-unmade"), |value| {
                body(&CommandAnswer::Output(value))
            }),
        TableAnswer::Refused(reason) => refused(match reason {
            Reason::Stale => "stale",
            Reason::Owned => "owned",
            Reason::UnknownStage => "unknown-stage",
            Reason::Bound => "bound",
        }),
    }
}

/// A refusal with a door-style code.
pub fn refused(code: &'static str) -> Answer {
    CodeWord::parse(code).map_or(Answer::Refused("answer-unmade"), |word| {
        body(&CommandAnswer::Refused(Refusal {
            code: RefusalCode::Door(word),
            detail: None,
        }))
    })
}

fn body(answer: &CommandAnswer) -> Answer {
    encode_answer(answer).map_or(Answer::Refused("answer-unmade"), Answer::Body)
}
