//! Pattern: Port – what the handler needs from the host, nothing more.

use fs_workflow_programs::Provenance;

/// The judgement of the seat of a verified call of type `V`.
pub trait Seat<V> {
    /// Whether the call comes from EXACTLY the package host's seat (seat name and kind from the door's stamp, never the profile alone).
    fn is_package_host(&self, call: &V) -> bool;

    /// Who caused the call, for the record: the seat itself, or the person or AI actor of the job behind a run stamp.
    fn provenance(&self, call: &V) -> Provenance;
}

/// Seconds since the epoch, from the host's clock (the table knows no clock).
pub trait Clock {
    /// Now, in seconds.
    fn now(&self) -> u64;
}
