//! The bounds of one call, data of the host (set by the caller, never read from a call).
//!
//! Pattern: Value Object – the immutable limits of the table, copied into it once.

/// Limits of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// Most programs one package may list.
    pub programs_per_package: usize,
    /// Most pages of one paged sync.
    pub sync_pages: u32,
    /// Most packages on one page of a paged sync.
    pub packages_per_page: usize,
    /// Seconds a staged list or the pages of a sync may wait.
    pub stage_seconds: u64,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            programs_per_package: 64,
            sync_pages: 64,
            packages_per_page: 15,
            stage_seconds: 3600,
        }
    }
}
