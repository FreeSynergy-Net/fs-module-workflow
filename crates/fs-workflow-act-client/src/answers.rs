//! Pattern: Value Object (closed set) – the codes the client answers with when there is no answer from the host.

use fs_core_command::{CodeWord, CommandAnswer, Refusal, RefusalCode};

/// The door gave no stamp for this connection.
pub const NO_STAMP: &str = "act-no-stamp";
/// The host could not be reached (no connection, no hello, a broken frame).
pub const UNREACHABLE: &str = "act-unreachable";
/// The host refused the call (the one equal refusal).
pub const REFUSED: &str = "act-refused";
/// The command could not be written in its canonical form (too long or too many parameters): nothing was sent.
pub const COMMAND_BAD: &str = "act-command-bad";
/// The host's answer is not an answer of the command format.
pub const BAD_ANSWER: &str = "act-answer-bad";

/// The refusal with this code.
pub fn refused(code: &'static str) -> CommandAnswer {
    let code = CodeWord::parse(code).map_or(RefusalCode::WordUnknown, RefusalCode::Door);
    CommandAnswer::Refused(Refusal { code, detail: None })
}
