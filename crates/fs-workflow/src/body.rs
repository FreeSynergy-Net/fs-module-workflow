//! Pattern: Null Object – the reserved body of a workflow: always empty, never read (OX-2 is not designed).

/// Pattern: Null Object – the place of the later body of a workflow (the kind lists the read-only field `body`). It holds nothing
/// and cannot be filled from outside; when OX-2 is designed it becomes a real object and this one goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Body {
    reserved: (),
}

impl Body {
    /// The empty body.
    #[must_use]
    pub fn empty() -> Self {
        Self { reserved: () }
    }

    /// Always yes: nothing is stored here.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        let Self { reserved: () } = self;
        true
    }
}
