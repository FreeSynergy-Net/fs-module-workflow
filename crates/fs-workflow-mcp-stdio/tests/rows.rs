//! Rows of the stdio server (cut sections 5 and 6): initialize, the list filtered by the grants, a call that answers, a refusal that comes
//! back as a tool error (never a protocol error), a call that does not read is `mcp-syntax`, an unlisted name is forwarded anyway.
//! The server runs over an in-memory duplex pair of `rmcp`; the fakes are the style of the entry crate's rows.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use fs_core_command::Command;
use fs_core_value::{CheckedName as _, CommandWord, ModuleName};
use fs_format_mcp::Tools;
use fs_workflow_mcp::ToolSpec;
use fs_workflow_mcp_entry::{
    CallLog, Door, Entry, LogFailed, LogLine, Outcome, Refusal, Seat, SessionFacts,
};
use fs_workflow_mcp_stdio::serve_on;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::serve_client;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _};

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
    calls: Arc<AtomicUsize>,
}

impl Door for FakeDoor {
    type Session = DoorSession;

    fn login(&self, actor: &str) -> Result<DoorSession, Refusal> {
        Ok(DoorSession {
            actor: actor.to_owned(),
        })
    }

    fn call(&self, _session: &DoorSession, _command: &Command) -> Result<String, Refusal> {
        self.calls.fetch_add(1, Ordering::SeqCst);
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
        .map(|name| {
            ToolSpec::new(name, &format!("the tool {name}"), r#"{"type":"object"}"#)
                .unwrap_or_else(|_| panic!("a schema that is one object"))
        })
        .collect()
}

fn open_entry(
    refuse_call: Option<&'static str>,
) -> (Entry<FakeDoor, Ledger>, Ledger, Arc<AtomicUsize>) {
    let ledger = Ledger::default();
    let calls = Arc::new(AtomicUsize::new(0));
    let entry = Entry::open(
        FakeDoor {
            refuse_call,
            calls: Arc::clone(&calls),
        },
        ledger.clone(),
        tools(),
        "claude-strategy",
    )
    .unwrap_or_else(|_| panic!("login"));
    (entry, ledger, calls)
}

/// A running client against a server over an in-memory pair, and the ledger of the entry.
async fn connect(
    refuse_call: Option<&'static str>,
) -> (rmcp::service::RunningService<rmcp::RoleClient, ()>, Ledger) {
    let (entry, ledger, _) = open_entry(refuse_call);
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

/// One raw JSON line to the server, then lines read until the answer of `id` (the server may send nothing else first).
async fn raw_answer(
    lines: &mut tokio::io::Lines<
        tokio::io::BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
    >,
    id: u64,
) -> serde_json::Value {
    loop {
        let line = tokio::time::timeout(std::time::Duration::from_secs(5), lines.next_line())
            .await
            .unwrap_or_else(|_| panic!("the server answers, it does not hang"))
            .unwrap_or_else(|_| panic!("read"))
            .unwrap_or_else(|| panic!("the server closed"));
        let value: serde_json::Value =
            serde_json::from_str(&line).unwrap_or_else(|_| panic!("a JSON line"));
        if value.get("id") == Some(&serde_json::json!(id)) {
            return value;
        }
    }
}

#[tokio::test]
async fn arguments_that_are_not_an_object_never_reach_the_entry_or_the_door() {
    let (entry, ledger, calls) = open_entry(None);
    let (client_side, server_side) = tokio::io::duplex(65536);
    tokio::spawn(serve_on(entry, specs(), server_side));
    let (read, mut write) = tokio::io::split(client_side);
    let mut lines = tokio::io::BufReader::new(read).lines();
    let send = |text: String| format!("{text}\n");
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"row","version":"0"}}}"#;
    write
        .write_all(send(init.to_owned()).as_bytes())
        .await
        .unwrap();
    let _ = raw_answer(&mut lines, 1).await;
    let ready = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    write
        .write_all(send(ready.to_owned()).as_bytes())
        .await
        .unwrap();
    for (id, arguments) in [(2_u64, r#""text""#), (3, "[1,2]")] {
        let request = format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"workflow-run-status","arguments":{arguments}}}}}"#
        );
        write.write_all(send(request).as_bytes()).await.unwrap();
        let answer = raw_answer(&mut lines, id).await;
        assert!(answer.get("error").is_some() && answer.get("result").is_none());
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(ledger.lines.lock().unwrap().is_empty());
}
