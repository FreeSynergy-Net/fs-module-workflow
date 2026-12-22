//! Pattern: Value Object (a closed set of a standard) – the ActivityStreams 2 type of the actor of a step.

use fs_kernel_types::TypeProblem;

/// The AS2 actor types (`https://www.w3.org/TR/activitystreams-vocabulary/#actor-types`, a standard vocabulary): a closed set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ActorType {
    /// `Person`.
    Person,
    /// `Service`.
    Service,
    /// `Application`.
    Application,
    /// `Group`.
    Group,
    /// `Organization`.
    Organization,
}

impl ActorType {
    /// The type named `word` (case counts: the vocabulary is upper camel).
    ///
    /// # Errors
    /// `Empty`, or `NotInList`.
    pub fn parse(word: &str) -> Result<Self, TypeProblem> {
        match word {
            "" => Err(TypeProblem::Empty),
            "Person" => Ok(Self::Person),
            "Service" => Ok(Self::Service),
            "Application" => Ok(Self::Application),
            "Group" => Ok(Self::Group),
            "Organization" => Ok(Self::Organization),
            _ => Err(TypeProblem::NotInList),
        }
    }

    /// The word of the vocabulary (edge only).
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Service => "Service",
            Self::Application => "Application",
            Self::Group => "Group",
            Self::Organization => "Organization",
        }
    }
}
