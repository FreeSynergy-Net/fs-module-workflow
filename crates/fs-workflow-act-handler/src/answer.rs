//! Pattern: Adapter – the answers of the Act path as `fs-command-answer/1` bodies.

use fs_core_command::{CodeWord, CommandAnswer, FormatName, Refusal, RefusalCode, encode_answer};
use fs_core_connector::Answer;
use fs_core_value::ObjectId;
use fs_workflow_act::ActRefusal;

/// The refusal code of a missing workflow.
pub const WORKFLOW_MISSING: &str = "workflow-missing";

/// The refusal code of a word no workflow is bound to.
pub const NO_WORKFLOW_FOR_WORD: &str = "no-workflow-for-word";

/// `Object(run id)`.
pub fn started(run: ObjectId) -> Answer {
    body(&CommandAnswer::Object(run))
}

/// The refusal of a command that does not read: `<format>-syntax`, `word-unknown` or the code of the cause.
pub fn refused_command(why: ActRefusal) -> Answer {
    let code = match why {
        ActRefusal::Syntax => FormatName::parse("fs-command").map(RefusalCode::FormatSyntax),
        ActRefusal::NotAct | ActRefusal::NotWorkflow => Ok(RefusalCode::WordUnknown),
        other => CodeWord::parse(other.code()).map(RefusalCode::Door),
    };
    code.map_or(Answer::Refused("answer-unmade"), refusal)
}

/// A refusal with a door-style code (a start refused, a missing workflow).
pub fn refused_with(code: &'static str) -> Answer {
    CodeWord::parse(code).map_or(Answer::Refused("answer-unmade"), |word| {
        refusal(RefusalCode::Door(word))
    })
}

fn refusal(code: RefusalCode) -> Answer {
    body(&CommandAnswer::Refused(Refusal { code, detail: None }))
}

fn body(answer: &CommandAnswer) -> Answer {
    encode_answer(answer).map_or(Answer::Refused("answer-unmade"), Answer::Body)
}
