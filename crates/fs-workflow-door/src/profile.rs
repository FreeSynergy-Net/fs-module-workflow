//! The profile a workflow asks for: named by the workflow OBJECT, never by the caller.
//!
//! Pattern: Adapter (over the foreign part of a workflow, as `ActionBinding` is) – reads `freesynergy.net:profile` from the
//! document metadata; a workflow that names none asks for the shipped default (data, `data/default-profile.txt`). An unreadable
//! name is NOT replaced by the default: it is refused (a profile never widens by a typo).

use fs_interfaces::module::{Refusal, kinds};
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
/// Fail closed: a foreign part that does not parse refuses (`bad-profile`) and NEVER falls back to the default, because a part
/// that was skipped could have been the one that named a narrower or other profile. (Interim: the stored YAML of the foreign parts
/// is the only place the metadata lives today; a typed accessor at `fs-workflow` ends the re-parse, see the CHECKLIST card.)
///
/// # Errors
/// `bad-arguments` (detail `bad-profile`) when a part does not parse, when the profile is not text, or when it is not a profile name.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn profile_of(workflow: &Workflow) -> Result<ProfileRef, Refusal> {
    let bad = || Refusal::saying(&kinds::BAD_ARGUMENTS, "bad-profile");
    let mut named: Option<String> = None;
    for part in &workflow.foreign {
        let top: Yaml = serde_norway::from_str(&part.source().canonical()).map_err(|_| bad())?;
        let Some(value) = top
            .get("document")
            .and_then(|d| d.get("metadata"))
            .and_then(|m| m.get(PROFILE))
        else {
            continue;
        };
        let text = value.as_str().ok_or_else(bad)?;
        if named.replace(text.to_owned()).is_some() {
            return Err(bad());
        }
    }
    match named {
        None => ProfileRef::named(DEFAULT.trim()),
        Some(name) => ProfileRef::named(&name),
    }
}
