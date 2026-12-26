//! Pattern: Factory – the one place that makes the checked name of the `subject` parameter.

use crate::SUBJECT;

/// [`SUBJECT`] as a checked parameter name (a row proves the constant parses, so the `expect` here cannot fire).
///
/// # Panics
/// Never: `subject` is a kebab word, and the row `the_subject_name_parses` keeps it so.
#[must_use]
pub fn subject_name() -> fs_core_command::ParamName {
    fs_core_command::ParamName::parse(SUBJECT).expect("the subject name is a kebab word")
}
