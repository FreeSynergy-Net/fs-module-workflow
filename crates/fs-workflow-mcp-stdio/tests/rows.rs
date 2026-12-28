//! Rows of the stdio server (cut sections 5 and 6): initialize, the list filtered by the grants, a call that answers, a refusal that comes
//! back as a tool error (never a protocol error), a call that does not read is `mcp-syntax`, an unlisted name is forwarded anyway.
//! The server runs over an in-memory duplex pair of `rmcp`; the fakes are the style of the entry crate's rows.

use std::sync::{Arc, Mutex};

use fs_core_command::Command;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};
use fs_format_mcp::Tools;
use fs_workflow_mcp_entry::{
    CallLog, Door, Entry, LogFailed, LogLine, Outcome, Refusal, Seat, Session,
};
use fs_workflow_mcp_stdio::{ToolSpec, serve_on};
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::serve_client;

struct FakeDoor {
    refuse_call: Option<&'static str>,
}

impl Door for FakeDoor {
    fn login(&self, actor: &str) -> Result<Session, Refusal> {
        Ok(Session::new(
            actor,
            Some("anna"),
            Seat::Ai,
            &["workflow-run-status"],
        ))
    }

    fn call(&self, _session: &Session, _command: &Command) -> Result<String, Refusal> {
        self.refuse_call
            .map_or_else(|| Ok("run-1".to_owned()), |code| Err(Refusal::new(code)))
    }
}

#[derive(Clone, Default)]
struct Ledger {
    lines: Arc<Mutex<Vec<LogLine>>>,
}

impl CallLog for Ledger {
    fn record(&self, line: &LogLine) -> Result<(), LogFailed> {
        self.lines.lock().map_err(|_| LogFailed)?.push(line.clone());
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

fn specs() -> Vec<ToolSpec> {
    ["workflow-run", "workflow-run-status"]
        .iter()
        .map(|name| ToolSpec {
            name: (*name).to_owned(),
            description: format!("the tool {name}"),
            input_schema_json: r#"{"type":"object"}"#.to_owned(),
        })
        .collect()
}

/// A running client against a server over an in-memory pair, and the ledger of the entry.
async fn connect(
    refuse_call: Option<&'static str>,
) -> (rmcp::service::RunningService<rmcp::RoleClient, ()>, Ledger) {
    let ledger = Ledger::default();
    let entry = Entry::open(
        FakeDoor { refuse_call },
        ledger.clone(),
        tools(),
        "claude-strategy",
    )
    .unwrap_or_else(|_| panic!("login"));
    let (client_side, server_side) = tokio::io::duplex(65536);
    tokio::spawn(serve_on(entry, specs(), server_side));
    let client = serve_client((), client_side)
        .await
        .unwrap_or_else(|_| panic!("initialize"));
    (client, ledger)
}

fn text(result: &CallToolResult) -> &str {
    result
        .content
        .first()
        .and_then(|block| block.as_text())
        .map_or("", |text| text.text.as_str())
}

async fn call(
    client: &rmcp::service::RunningService<rmcp::RoleClient, ()>,
    tool: &'static str,
) -> CallToolResult {
    client
        .call_tool(CallToolRequestParams::new(tool))
        .await
        .unwrap_or_else(|_| panic!("a tool error is a result, not a protocol error"))
}

#[tokio::test]
async fn the_list_shows_only_granted_tools() {
    let (client, _) = connect(None).await;
    let names: Vec<String> = client
        .list_all_tools()
        .await
        .unwrap_or_else(|_| panic!("list"))
        .into_iter()
        .map(|tool| tool.name.to_string())
        .collect();
    assert_eq!(names, vec!["workflow-run-status".to_owned()]);
}

#[tokio::test]
async fn a_call_that_answers_is_a_result_and_is_logged() {
    let (client, ledger) = connect(None).await;
    let result = call(&client, "workflow-run-status").await;
    assert_eq!((text(&result), result.is_error), ("run-1", Some(false)));
    let outcomes: Vec<Outcome> = ledger
        .lines
        .lock()
        .unwrap()
        .iter()
        .map(|line| line.outcome.clone())
        .collect();
    assert_eq!(outcomes, vec![Outcome::Started, Outcome::Answered]);
}

#[tokio::test]
async fn a_refusal_of_the_door_is_a_tool_error_not_a_protocol_error() {
    let (client, _) = connect(Some("not-allowed")).await;
    let result = call(&client, "workflow-run-status").await;
    assert_eq!(
        (text(&result), result.is_error),
        ("not-allowed", Some(true))
    );
}

#[tokio::test]
async fn a_tool_the_list_did_not_show_is_forwarded_by_name_and_the_door_decides() {
    let (client, _) = connect(Some("ai-seat-refused")).await;
    let result = call(&client, "workflow-run").await;
    assert_eq!(
        (text(&result), result.is_error),
        ("ai-seat-refused", Some(true))
    );
}

#[tokio::test]
async fn a_call_that_does_not_read_is_the_tool_error_mcp_syntax() {
    let (client, _) = connect(None).await;
    let result = call(&client, "no-such-tool").await;
    assert_eq!((text(&result), result.is_error), ("mcp-syntax", Some(true)));
}
