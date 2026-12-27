//! Pattern: Adapter – a fixed table of modules (socket path and host name) as the runner's [`Modules`]; the installed-modules state
//! replaces it later behind the same port.

use std::collections::BTreeMap;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use fs_core_contract::names::HostName;
use fs_core_value::ModuleName;

use crate::Modules;

/// Where each known module listens, and the host name its stamps are made for.
#[derive(Clone, Debug, Default)]
pub struct FixedModules {
    table: BTreeMap<String, (PathBuf, HostName)>,
}

impl FixedModules {
    /// An empty table: every module is unreachable.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one module (a later entry for the same name replaces the earlier one).
    #[must_use]
    pub fn with(mut self, module: &str, socket: impl Into<PathBuf>, host: HostName) -> Self {
        self.table.insert(module.to_owned(), (socket.into(), host));
        self
    }
}

impl Modules for FixedModules {
    type Stream = UnixStream;

    fn open(&self, module: &ModuleName) -> std::io::Result<(UnixStream, HostName)> {
        let (socket, host) = self
            .table
            .get(&module.to_string())
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no such module"))?;
        Ok((UnixStream::connect(socket)?, host.clone()))
    }
}
