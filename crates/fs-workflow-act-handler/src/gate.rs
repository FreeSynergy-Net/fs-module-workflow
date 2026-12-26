//! Pattern: Port – the door's decision about one verified call.

/// Whether a verified call of type `V` may start a run. The real implementation is the door's owner rule plus its write grant.
pub trait Gate<V> {
    /// Passes the call, or says the stable code of the refusal (the caller only ever sees the one equal refusal; the code is for the audit).
    ///
    /// # Errors
    /// The code of the refusal.
    fn admits(&self, call: &V) -> Result<(), &'static str>;
}
