//! The entry: list and call over one session.
//!
//! Pattern: Facade (reads with the format crate, logs, asks the door, answers; adds no right).

use fs_format_mcp::{Tools, read_tool_call};

use crate::door::{Door, Refusal, SessionFacts as _};
use crate::log::{CallLog, LogLine, Outcome};

/// The stable code of every call that does not read (the format's refusal `mcp-syntax`; the failing place stays out of the answer).
const SYNTAX_CODE: &str = "mcp-syntax";

/// What a tool call answers: text and whether it is an error (an MCP tool error, never a protocol error).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolResult {
    /// The text: the result of the door, or the stable refusal code.
    pub text: String,
    /// True for a refusal.
    pub is_error: bool,
}

impl ToolResult {
    fn refused(code: &str) -> Self {
        Self {
            text: code.to_owned(),
            is_error: true,
        }
    }
}

/// One narrowed session over a door and a log.
pub struct Entry<D: Door, L: CallLog> {
    door: D,
    log: L,
    tools: Tools,
    session: D::Session,
}

impl<D: Door, L: CallLog> Entry<D, L> {
    /// Log in as `actor`; only a session the door gave builds an entry, so no call goes out un-narrowed.
    ///
    /// # Errors
    /// The door's [`Refusal`] (`login-needed` for no registered actor).
    pub fn open(door: D, log: L, tools: Tools, actor: &str) -> Result<Self, Refusal> {
        let session = door.login(actor)?;
        Ok(Self {
            door,
            log,
            tools,
            session,
        })
    }

    /// The session.
    #[must_use]
    pub const fn session(&self) -> &D::Session {
        &self.session
    }

    /// The tool names the session is granted, out of the listed words (a convenience filter).
    #[must_use]
    pub fn list(&self, names: &[String]) -> Vec<String> {
        names
            .iter()
            .filter(|tool| self.session.grants(tool))
            .cloned()
            .collect()
    }

    /// One tool call: read, log, ask the door, log, answer.
    #[must_use]
    pub fn call(&self, tool: &str, arguments: &str) -> ToolResult {
        let command = match read_tool_call(tool, arguments, &self.tools) {
            Ok(command) => command,
            Err(_) => {
                let code = SYNTAX_CODE.to_owned();
                return self.finish(
                    tool,
                    &[],
                    Outcome::Refused(code.clone()),
                    ToolResult::refused(&code),
                );
            }
        };
        let names: Vec<String> = command
            .params()
            .iter()
            .map(|(name, _)| name.as_str().to_owned())
            .collect();
        if self.write(tool, &names, Outcome::Started).is_err() {
            return ToolResult::refused("log-failed");
        }
        match self.door.call(&self.session, &command) {
            Ok(text) => self.finish(
                tool,
                &names,
                Outcome::Answered,
                ToolResult {
                    text,
                    is_error: false,
                },
            ),
            Err(refusal) => {
                let code = refusal.code().to_owned();
                self.finish(
                    tool,
                    &names,
                    Outcome::Refused(code.clone()),
                    ToolResult::refused(&code),
                )
            }
        }
    }

    /// Write the outcome line; the answer is withheld when it cannot be written.
    fn finish(
        &self,
        tool: &str,
        names: &[String],
        outcome: Outcome,
        answer: ToolResult,
    ) -> ToolResult {
        if self.write(tool, names, outcome).is_err() {
            return ToolResult::refused("log-failed");
        }
        answer
    }

    fn write(
        &self,
        tool: &str,
        names: &[String],
        outcome: Outcome,
    ) -> Result<(), crate::log::LogFailed> {
        self.log.record(&LogLine {
            actor: self.session.actor().to_owned(),
            voucher: self.session.voucher().map(str::to_owned),
            tool: loggable(tool),
            outcome,
            argument_names: names.to_vec(),
        })
    }
}

/// The longest tool name written to the log, in bytes.
const TOOL_NAME_MAX: usize = 64;

/// The marker logged for a name that is too long or holds a character no tool name has (a caller's text never reaches the log raw).
const UNREADABLE_NAME: &str = "unreadable-name";

/// The tool name as the log may hold it: short, and only the characters of a tool name; anything else is the fixed marker.
fn loggable(tool: &str) -> String {
    let plain = !tool.is_empty()
        && tool.len() <= TOOL_NAME_MAX
        && tool
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    if plain {
        tool.to_owned()
    } else {
        UNREADABLE_NAME.to_owned()
    }
}
