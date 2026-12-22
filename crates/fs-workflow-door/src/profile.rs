//! The profile a workflow asks for: named by the workflow OBJECT, never by the caller.
//!
//! Pattern: Adapter (over the typed metadata of a workflow) – reads `freesynergy.net:profile` from `document.metadata`; a workflow that names none asks for the shipped default (data, `data/default-profile.txt`). An unreadable
//! name is NOT replaced by the default: it is refused (a profile never widens by a typo).

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::ProfileRef;
use fs_workflow::{MetadataValue, Workflow};

/// The document metadata key that names the profile of a workflow.
const PROFILE: &str = "freesynergy.net:profile";

/// The shipped default profile name.
const DEFAULT: &str = include_str!("../data/default-profile.txt");

/// The profile `workflow` asks for, from the TYPED metadata the importer read once (no YAML is parsed here).
///
/// Fail closed: an entry under the profile key that could not be typed (it is not a scalar) or is not a text refuses
/// (`bad-profile`); it never falls back to the default, because the entry could have named a narrower or other profile. Only a
/// workflow that has no such entry at all asks for the shipped default.
///
/// # Errors
/// `bad-arguments` (detail `bad-profile`) when the profile is not a text, is untypable, or is not a profile name.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn profile_of(workflow: &Workflow) -> Result<ProfileRef, Refusal> {
    let bad = || Refusal::saying(&kinds::BAD_ARGUMENTS, "bad-profile");
    let metadata = &workflow.metadata;
    match metadata.get(PROFILE) {
        Some(MetadataValue::Text(name)) => ProfileRef::named(name),
        Some(_) => Err(bad()),
        // absent among the typed entries: the default only when every entry was typed (an untyped one might be the profile)
        None if metadata.untyped() > 0 => Err(bad()),
        None => ProfileRef::named(DEFAULT.trim()),
    }
}
