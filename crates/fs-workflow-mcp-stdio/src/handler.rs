//! The `rmcp` handler: list and call, both handed to the entry.
//!
//! Pattern: Adapter (MCP request in, entry call, MCP result out).

use std::sync::Arc;

use fs_workflow_mcp::ToolSpec;
use fs_workflow_mcp_entry::{CallLog, Door, Entry, ToolResult};
use rmcp::ErrorData;
use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};

use crate::serve::ServeError;
use crate::tool::tool_of;

/// The arguments text when the client sent none.
const NO_ARGUMENTS: &str = "{}";

/// The stable code when the blocking task of the entry panicked or was cancelled.
const ENTRY_FAILED: &str = "entry-failed";

pub(crate) struct Server<D: Door, L: CallLog> {
    entry: Arc<Entry<D, L>>,
    tools: Vec<Tool>,
}

impl<D: Door, L: CallLog> Server<D, L> {
    pub(crate) fn new(entry: Entry<D, L>, specs: &[ToolSpec]) -> Result<Self, ServeError> {
        let tools = specs.iter().map(tool_of).collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            entry: Arc::new(entry),
            tools,
        })
    }

    /// The declared tools the session is granted (the entry's filter).
    fn granted(&self) -> Vec<Tool> {
        let names: Vec<String> = self.tools.iter().map(|t| t.name.to_string()).collect();
        let shown = self.entry.list(&names);
        self.tools
            .iter()
            .filter(|tool| shown.iter().any(|name| name.as_str() == tool.name.as_ref()))
            .cloned()
            .collect()
    }
}

impl<D, L> ServerHandler for Server<D, L>
where
    D: Door + Send + Sync + 'static,
    D::Session: Send + Sync + 'static,
    L: CallLog + Send + Sync + 'static,
{
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl std::future::Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(self.granted())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.map_or_else(
            || NO_ARGUMENTS.to_owned(),
            |object| serde_json::Value::Object(object).to_string(),
        );
        // By name, even when the name was never listed: the door is the wall.
        // The entry is synchronous (a real door client blocks): off the async threads, and a lost task is a tool error.
        let entry = Arc::clone(&self.entry);
        let name = request.name.to_string();
        let answer = tokio::task::spawn_blocking(move || entry.call(&name, &arguments))
            .await
            .unwrap_or_else(|_| ToolResult {
                text: ENTRY_FAILED.to_owned(),
                is_error: true,
            });
        let content = vec![ContentBlock::text(answer.text)];
        let result = if answer.is_error {
            CallToolResult::error(content)
        } else {
            CallToolResult::success(content)
        };
        Ok(CallToolResponse::Complete(result))
    }
}
