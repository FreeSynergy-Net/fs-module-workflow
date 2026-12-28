//! Pattern: Value Object – where the run goes after a step, and one branch of a `switch`.

use crate::{StepId, Test};

/// Pattern: Value Object (closed set of three) – where the run goes after a step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// The next step of the flat plan that is not the body of a `do`.
    Continue,
    /// Continue at this step.
    Goto(StepId),
    /// The workflow is finished.
    End,
}

/// One branch of a `switch`: when its closed [`Test`] holds, go `then`. There is no expression language: a test is the answer of an
/// earlier step (`yes` / `no` / `open`), a typed field it reported compared by equals / not equals / at least, or an `&&` of those.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    /// The test of this branch.
    pub test: Test,
    /// Where to go.
    pub then: Next,
}
