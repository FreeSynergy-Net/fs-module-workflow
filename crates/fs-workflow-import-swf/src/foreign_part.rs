//! Pattern: Factory – the ONE place that makes a [`Foreign`] part of a source text (format, text, reason), so every part is made alike.

use fs_kernel_formats::MediaType;
use fs_kernel_types::{BasicValue, CheckedName, MultilineText};
use fs_workflow::{Foreign, ForeignReason};

use crate::{FOREIGN_MEDIA_TYPE, WalkProblem};

/// A foreign part holding `source` for `reason`.
///
/// # Errors
/// [`WalkProblem::Text`] when `source` is not a valid multi-line text (the file is then refused, never cut).
pub fn foreign(source: &str, reason: &str) -> Result<Foreign, WalkProblem> {
    let format = MediaType::new(FOREIGN_MEDIA_TYPE).ok_or(WalkProblem::Text("media type"))?;
    let source = MultilineText::parse(source).map_err(|_| WalkProblem::Text("foreign source"))?;
    let reason = ForeignReason::parse(reason).map_err(|_| WalkProblem::Text("foreign reason"))?;
    Ok(Foreign::new(format, source, reason))
}
