//! The family of a workflow name: the word before its first dot or hyphen (`object.create.direct` is of the family `object`, `build-library` of `build`).
//!
//! Pattern: Value Object - the family the grouped list sorts and heads its rows by; a name with neither is its own family.

use fs_kernel_types::CheckedName as _;
use fs_kernel_types::WorkflowName;

/// The family a workflow name belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Family(String);

impl Family {
    /// The family of `name`: everything before the first dot or hyphen, else the whole name.
    pub(crate) fn of(name: &WorkflowName) -> Self {
        let text = name.as_str();
        Self(text.split(['.', '-']).next().unwrap_or(text).to_owned())
    }

    /// The family as the word the list shows.
    pub(crate) fn word(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::Family;
    use fs_kernel_types::CheckedName as _;
    use fs_kernel_types::WorkflowName;

    fn family(name: &str) -> String {
        Family::of(&WorkflowName::parse(name).expect("name"))
            .word()
            .to_owned()
    }

    /// Row `family.first-word`: the word before the first dot heads the family.
    #[test]
    fn the_first_word_is_the_family() {
        assert_eq!(family("object.create.direct"), "object");
        assert_eq!(family("build.make.direct"), "build");
    }

    /// Row `family.hyphen`: the shipped flows are hyphenated; the first word is the family.
    #[test]
    fn a_hyphenated_name_is_of_its_first_word() {
        assert_eq!(family("program-new"), "program");
        assert_eq!(family("build-library"), "build");
    }

    /// Row `family.single-word`: a name with neither a dot nor a hyphen is its own family.
    #[test]
    fn a_single_word_is_its_own_family() {
        assert_eq!(family("bugfix"), "bugfix");
    }
}
