//! Start and run the server.
//!
//! Pattern: Adapter (builds the handler, hands it to `rmcp`, waits until the client is gone).

use std::error::Error;
use std::fmt;

use fs_workflow_mcp::ToolSpec;
use fs_workflow_mcp_entry::{CallLog, Door, Entry};
use rmcp::serve_server;
use rmcp::service::RoleServer;
use rmcp::transport::{IntoTransport, stdio};

use crate::handler::Server;

/// Why the server did not run or stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServeError {
    /// The input schema of the named tool is not one JSON object (nothing was served).
    BadSchema(String),
    /// The client never completed the start-up of the protocol (closed early or sent no `initialize`).
    Start(String),
    /// The running server ended with a failure of its own task.
    Stopped(String),
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadSchema(tool) => write!(f, "bad-schema: {tool}"),
            Self::Start(why) => write!(f, "start-failed: {why}"),
            Self::Stopped(why) => write!(f, "stopped: {why}"),
        }
    }
}

impl Error for ServeError {}

/// Serve the entry over the standard input and output until the client closes them.
///
/// # Errors
/// [`ServeError`].
pub async fn serve_stdio<D, L>(entry: Entry<D, L>, tools: Vec<ToolSpec>) -> Result<(), ServeError>
where
    D: Door + Send + Sync + 'static,
    D::Session: Send + Sync + 'static,
    L: CallLog + Send + Sync + 'static,
{
    serve_on(entry, tools, stdio()).await
}

/// Serve the entry over any transport of `rmcp` (the rows use an in-memory pair).
///
/// # Errors
/// [`ServeError`].
pub async fn serve_on<D, L, T, E, A>(
    entry: Entry<D, L>,
    tools: Vec<ToolSpec>,
    transport: T,
) -> Result<(), ServeError>
where
    D: Door + Send + Sync + 'static,
    D::Session: Send + Sync + 'static,
    L: CallLog + Send + Sync + 'static,
    T: IntoTransport<RoleServer, E, A>,
    E: Error + Send + Sync + 'static,
{
    let server = Server::new(entry, &tools)?;
    let running = serve_server(server, transport)
        .await
        .map_err(|why| ServeError::Start(why.to_string()))?;
    running
        .waiting()
        .await
        .map(|_| ())
        .map_err(|why| ServeError::Stopped(why.to_string()))
}
