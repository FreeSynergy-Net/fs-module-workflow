//! The bounds of one call, data of the host (set by the caller, never read from a call).

/// Limits of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// Most programs one package may list.
    pub programs_per_package: usize,
    /// Most characters of one program name.
    pub name_length: usize,
    /// Seconds a staged list may wait for its commit.
    pub stage_seconds: u64,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            programs_per_package: 64,
            name_length: 64,
            stage_seconds: 3600,
        }
    }
}
