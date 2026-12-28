//! Rows of the entry (cut section 6): no session, a refused call is a tool error, the log comes before the answer, a log that fails
//! refuses, only argument NAMES are logged, the list is filtered by the grants.

use std::cell::RefCell;

use fs_core_command::Command;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};
use fs_format_mcp::Tools;
use fs_workflow_mcp_entry::{
    CallLog, Door, Entry, LogFailed, LogLine, Outcome, Refusal, Seat, SessionFacts,
};

/// The door's own session value (in the real door it holds the stamp and has no public constructor).
struct DoorSession {
    actor: String,
}

impl SessionFacts for DoorSession {
    fn actor(&self) -> &str {
        &self.actor
    }
    fn voucher(&self) -> Option<&str> {
        Some("anna")
    }
    fn seat(&self) -> Seat {
        Seat::Ai
    }
    fn grants(&self, tool: &str) -> bool {
        tool == "workflow-run-status"
    }
}

struct FakeDoor {
    refuse_call: Option<&'static str>,
    known: &'static [&'static str],
}

impl Door for FakeDoor {
    type Session = DoorSession;

    fn login(&self, actor: &str) -> Result<DoorSession, Refusal> {
        if !self.known.contains(&actor) {
            return Err(Refusal::new("login-needed"));
        }
        Ok(DoorSession {
            actor: actor.to_owned(),
        })
    }

    fn call(&self, _session: &DoorSession, _command: &Command) -> Result<String, Refusal> {
        self.refuse_call
            .map_or_else(|| Ok("run-1".to_owned()), |code| Err(Refusal::new(code)))
    }
}

#[derive(Default)]
struct Ledger {
    lines: RefCell<Vec<LogLine>>,
    fail_after: Option<usize>,
}

impl CallLog for &Ledger {
    fn record(&self, line: &LogLine) -> Result<(), LogFailed> {
        if self
            .fail_after
            .is_some_and(|n| self.lines.borrow().len() >= n)
        {
            return Err(LogFailed);
        }
        self.lines.borrow_mut().push(line.clone());
        Ok(())
    }
}

fn tools() -> Tools {
    let word = |m: &str, w: &str| {
        (
            ModuleName::parse(m).unwrap(),
            CommandWord::parse(w).unwrap(),
        )
    };
    Tools::new(vec![
        word("workflow", "run-status"),
        word("workflow", "run"),
    ])
    .unwrap()
}

fn entry<'a>(door: FakeDoor, ledger: &'a Ledger) -> Entry<FakeDoor, &'a Ledger> {
    Entry::open(door, ledger, tools(), "claude-strategy").unwrap_or_else(|_| panic!("login"))
}

const OPEN: FakeDoor = FakeDoor {
    refuse_call: None,
    known: &["claude-strategy"],
};

#[test]
fn no_registered_actor_is_login_needed() {
    let ledger = Ledger::default();
    let refused = Entry::open(OPEN, &ledger, tools(), "nobody")
        .err()
        .expect("refused");
    assert_eq!(refused.code(), "login-needed");
}

#[test]
fn the_list_shows_only_granted_tools() {
    let ledger = Ledger::default();
    let shown =
        entry(OPEN, &ledger).list(&["workflow-run".to_owned(), "workflow-run-status".to_owned()]);
    assert_eq!(shown, vec!["workflow-run-status".to_owned()]);
}

#[test]
fn an_answer_is_logged_before_it_returns_with_names_only() {
    let ledger = Ledger::default();
    let result = entry(OPEN, &ledger).call("workflow-run-status", r#"{"run":"secret-value-123"}"#);
    assert_eq!((result.text.as_str(), result.is_error), ("run-1", false));
    let lines = ledger.lines.borrow();
    assert_eq!(
        lines.iter().map(|l| l.outcome.clone()).collect::<Vec<_>>(),
        vec![Outcome::Started, Outcome::Answered]
    );
    assert!(
        lines
            .iter()
            .all(|l| l.argument_names == ["run"] && l.voucher.as_deref() == Some("anna"))
    );
    assert!(!format!("{lines:?}").contains("secret-value-123"));
}

#[test]
fn a_refusal_of_the_door_is_a_tool_error_with_its_code() {
    let ledger = Ledger::default();
    let door = FakeDoor {
        refuse_call: Some("not-allowed"),
        known: &["claude-strategy"],
    };
    let result = entry(door, &ledger).call("workflow-run", "{}");
    assert_eq!(
        (result.text.as_str(), result.is_error),
        ("not-allowed", true)
    );
    assert_eq!(
        ledger.lines.borrow().last().map(|l| l.outcome.clone()),
        Some(Outcome::Refused("not-allowed".to_owned()))
    );
}

#[test]
fn a_call_that_does_not_read_is_a_tool_error_and_logged() {
    let ledger = Ledger::default();
    let result = entry(OPEN, &ledger).call("no-such-tool", "{}");
    assert_eq!(
        (result.text.as_str(), result.is_error),
        ("mcp-syntax", true)
    );
    assert_eq!(ledger.lines.borrow().len(), 1);
}

#[test]
fn a_call_that_cannot_be_logged_is_refused_and_the_door_is_not_asked() {
    let ledger = Ledger {
        fail_after: Some(0),
        ..Ledger::default()
    };
    let door = FakeDoor {
        refuse_call: Some("door-was-asked"),
        known: &["claude-strategy"],
    };
    let result = entry(door, &ledger).call("workflow-run-status", "{}");
    assert_eq!(
        (result.text.as_str(), result.is_error),
        ("log-failed", true)
    );
}

#[test]
fn an_answer_whose_outcome_cannot_be_logged_is_withheld() {
    let ledger = Ledger {
        fail_after: Some(1),
        ..Ledger::default()
    };
    let result = entry(OPEN, &ledger).call("workflow-run-status", "{}");
    assert_eq!(
        (result.text.as_str(), result.is_error),
        ("log-failed", true)
    );
}

#[test]
fn a_raw_tool_name_never_reaches_the_log() {
    let ledger = Ledger::default();
    let hostile = format!("evil\u{202e}\n{}", "x".repeat(500));
    let _ = entry(OPEN, &ledger).call(&hostile, "{}");
    let lines = ledger.lines.borrow();
    assert!(lines.iter().all(|line| line.tool == "unreadable-name"));
}
