//! The profile a workflow asks for: named by the workflow OBJECT, never by the caller.
//!
//! Pattern: Adapter (over the foreign part of a workflow, as `ActionBinding` is) – reads `freesynergy.net:profile` from the
//! document metadata; a workflow that names none asks for the shipped default (data, `data/default-profile.txt`). An unreadable
//! name is NOT replaced by the default: it is refused (a profile never widens by a typo).

use fs_interfaces::module::Refusal;
use fs_interfaces::object::ProfileRef;
use fs_types::BasicValue as _;
use fs_workflow::Workflow;
use serde_norway::Value as Yaml;

/// The document metadata key that names the profile of a workflow.
const PROFILE: &str = "freesynergy.net:profile";

/// The shipped default profile name.
const DEFAULT: &str = include_str!("../data/default-profile.txt");

/// The profile `workflow` asks for.
///
/// # Errors
/// `bad-arguments` when the workflow names a profile that is not a profile name.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn profile_of(workflow: &Workflow) -> Result<ProfileRef, Refusal> {
    let named = workflow.foreign.iter().find_map(|part| {
        let top: Yaml = serde_norway::from_str(&part.source().canonical()).ok()?;
        let meta = top.get("document")?.get("metadata")?;
        meta.get(PROFILE).map(|v| v.as_str().map(str::to_owned))
    });
    match named {
        None => ProfileRef::named(DEFAULT.trim()),
        Some(Some(name)) => ProfileRef::named(&name),
        Some(None) => ProfileRef::named(""), // a profile that is not text: refused as a bad name
    }
}
