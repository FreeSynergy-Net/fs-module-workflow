//! Pattern: Registry entry – the declaration of the format package and its place in the format registry.

use fs_kernel_interfaces::object::{Format, Refused, Registry};
use fs_kernel_formats::{Ending, FormatSpec, KindKey, MediaType, Openness};
use fs_kernel_types::CheckedName;

use crate::{MEDIA_TYPE, SwfYaml};

/// The kind the package fills (the kind `workflows` of `commands.toml`).
pub const KIND: &str = "workflows";

/// What the package says it can do: reads Serverless Workflow YAML into `workflows`; writing is a later slice.
#[must_use]
pub fn declaration() -> FormatSpec {
    let mut spec = FormatSpec::new(media_type());
    spec.endings
        .extend(["yaml", "yml"].into_iter().filter_map(Ending::new));
    spec.reads = true;
    spec.shapes.extend(KindKey::parse(KIND).ok());
    spec.standard = "CNCF Serverless Workflow DSL 1.0".into();
    spec.open = Openness::Specification;
    spec.open_reason = "a free specification of the CNCF that implementations follow".into();
    spec.loses
        .push("comments inside the file (only the leading block is kept)".into());
    spec.loses
        .push("the original layout of a step (its text is written again by a YAML writer)".into());
    spec
}

/// Puts the package's format into `registry`: a new format is a new object, no existing code changes.
///
/// # Errors
/// [`Refused`] when the media type is already taken.
pub fn register(registry: &mut Registry<dyn Format>) -> Result<(), Refused> {
    registry.register(Box::new(SwfYaml::new()))?;
    Ok(())
}

/// The media type of the package, checked once (a test proves the constant reads).
///
/// # Panics
/// Never: `MEDIA_TYPE` is a valid media type.
#[must_use]
pub fn media_type() -> MediaType {
    MediaType::new(MEDIA_TYPE).expect("MEDIA_TYPE is a valid media type (proved by a test)")
}
