//! Pattern: Value Object (cut D7: never dropped silently) – a part of a source that has no object here, kept whole.

use crate::ForeignReason;
use fs_kernel_formats::MediaType;
use fs_kernel_types::MultilineText;

/// Pattern: Value Object – a part that has no object (a comment block, an expression beyond a path, an unknown task, a call
/// without a command): its source format, its source text as it stands and the reason. It is shown, exported back unchanged and
/// NEVER evaluated; a workflow with a foreign part is read and shown, and refuses to run (fail closed, later slice).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreign {
    format: MediaType,
    source: MultilineText,
    reason: ForeignReason,
}

impl Foreign {
    /// A foreign part of `format`, with its `source` text and the `reason` it has no object.
    #[must_use]
    pub fn new(format: MediaType, source: MultilineText, reason: ForeignReason) -> Self {
        Self {
            format,
            source,
            reason,
        }
    }

    /// The format the source is written in (a media type).
    #[must_use]
    pub fn format(&self) -> &MediaType {
        &self.format
    }

    /// The source text as it stood.
    #[must_use]
    pub fn source(&self) -> &MultilineText {
        &self.source
    }

    /// Why it has no object.
    #[must_use]
    pub fn reason(&self) -> &ForeignReason {
        &self.reason
    }
}
