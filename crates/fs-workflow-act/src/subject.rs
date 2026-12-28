//! Pattern: Factory – the one place that makes the checked name of the `subject` parameter.

/// The `subject` parameter as a checked name: the spelling lives in `fs-core-command` (one place, no reader builds it by hand).
#[must_use]
pub fn subject_name() -> fs_core_command::ParamName {
    fs_core_command::ParamName::subject()
}
