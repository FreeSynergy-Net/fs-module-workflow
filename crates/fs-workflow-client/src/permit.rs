//! What a run may do: the commands it may call and the steps it may spend.
//!
//! Pattern: Value object with a meet – two permits meet in what both allow; asking for more gains nothing.

use std::collections::BTreeSet;

use fs_kernel_types::CheckedName;
pub use fs_kernel_types::CommandKey;

/// The commands and the step budget of a profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permit {
    commands: BTreeSet<CommandKey>,
    steps: u32,
}

impl Permit {
    /// A permit of the listed commands and `steps` steps.
    #[must_use]
    pub fn new(commands: impl IntoIterator<Item = CommandKey>, steps: u32) -> Self {
        Self {
            commands: commands.into_iter().collect(),
            steps,
        }
    }

    /// The command that starts a run.
    ///
    /// # Panics
    /// Never: the key is a constant that has the form of a command key.
    #[must_use]
    pub fn start_command() -> CommandKey {
        CommandKey::parse("run.start").expect("run.start is a command key")
    }

    /// What both allow: the commands in both, the smaller budget.
    #[must_use]
    pub fn meet(&self, other: &Self) -> Self {
        Self {
            commands: self
                .commands
                .intersection(&other.commands)
                .cloned()
                .collect(),
            steps: self.steps.min(other.steps),
        }
    }

    /// Whether the command is listed.
    #[must_use]
    pub fn lists(&self, command: &CommandKey) -> bool {
        self.commands.contains(command)
    }

    /// The step budget.
    #[must_use]
    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// Whether every command of `self` is also in `other` and the budget is not larger.
    #[must_use]
    pub fn within(&self, other: &Self) -> bool {
        self.commands.is_subset(&other.commands) && self.steps <= other.steps
    }
}
