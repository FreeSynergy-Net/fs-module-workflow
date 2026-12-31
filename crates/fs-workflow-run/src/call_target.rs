//! Pattern: Strategy in a Registry – where a `call` goes: a module command, the forms, a notification, an operator.

use std::future::Future;
use std::pin::Pin;

use fs_kernel_decision::{Answer, NeedKey, Needed, Pending};
use fs_kernel_interfaces::module::{Applied, Refusal, Value, kinds};
use fs_kernel_interfaces::object::{Dispatch, Keyed, Refused, Registry};
use fs_workflow::CallRef;

/// What a call brought back. A command that was applied is `Yes`; an operator brings its own answer; `Open` is not done and never yes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Called {
    /// The change the door made, if the call was a command.
    pub applied: Option<Applied>,
    /// The answer a `switch` can read.
    pub answer: Answer,
    /// For `Open`: what the answer waits for; kept in the run's outcome.
    pub waiting: Option<Pending>,
    /// The typed fields the call reported (turned from the target's output ONCE, at its edge); read only by later `with` and `switch`.
    pub result: crate::StepResult,
}

impl Called {
    /// A command the door applied: `Yes`.
    #[must_use]
    pub fn applied(applied: Applied) -> Self {
        Self {
            applied: Some(applied),
            answer: Answer::Yes,
            waiting: None,
            result: crate::StepResult::none(),
        }
    }

    /// An operator that decided `Yes` or `No`; `Open` is [`Called::open`].
    #[must_use]
    pub fn answered(answer: Answer) -> Self {
        Self {
            applied: None,
            answer,
            waiting: None,
            result: crate::StepResult::none(),
        }
    }

    /// An operator that has not decided: it waits for `pending`.
    #[must_use]
    pub fn open(pending: Pending) -> Self {
        Self {
            applied: None,
            answer: Answer::Open,
            waiting: Some(pending),
            result: crate::StepResult::none(),
        }
    }

    /// The same call, with what it reported.
    #[must_use]
    pub fn with_result(mut self, result: crate::StepResult) -> Self {
        self.result = result;
        self
    }

    /// What an `Open` answer waits for; a target that did not say gets the need `answer`.
    #[must_use]
    pub fn pending(&self) -> Pending {
        self.waiting
            .clone()
            .unwrap_or_else(|| Pending::missing(Needed::of(NeedKey::fixed("answer"))))
    }
}

/// A call that is on its way: a boxed local future; a refusal is a value, never a panic.
pub type Calling<'a> = Pin<Box<dyn Future<Output = Result<Called, Refusal>> + 'a>>;

/// Pattern: Strategy – one object per namespace of a [`CallRef`] (`fs` = a module command through the caller's link; the forms, the
/// notification module and the operators are further objects). The namespaces that exist are the keys the composition root registers,
/// read from the catalog's data. A decision is asked of an operator here, never decided inline.
pub trait CallTarget: Keyed {
    /// Makes the call under `link` (the caller's own); the door or the operator decides.
    fn call<'a>(
        &'a self,
        call: &'a CallRef,
        with: &'a [Value],
        link: &'a dyn Dispatch,
    ) -> Calling<'a>;

    /// Whether this target ASKS a decision (an operator): its answer can be `No` or `Open`, so `TaskRegistry::check` demands a
    /// `switch` that reads it before any other step. A module command is not a decision (the default).
    fn asks_decision(&self) -> bool {
        false
    }

    /// The closed list of names of a PROTECTED-CHECK target (the namespace `check`); every other target answers `None`.
    fn protected_names(&self) -> Option<&[&'static str]> {
        None
    }
}

/// Pattern: Registry – the call targets by namespace (ONE target per namespace).
#[derive(Default)]
pub struct CallTargets {
    targets: Registry<dyn CallTarget>,
}

impl CallTargets {
    /// An empty set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the target of a namespace.
    ///
    /// # Errors
    /// `Refused::Taken` when the namespace has a target (no shadowing).
    pub fn register(&mut self, target: Box<dyn CallTarget>) -> Result<&mut Self, Refused> {
        // the namespace `check` belongs to the protected checks of the tool: no flow-side target takes it, and a protected target takes no other
        if (target.key() == crate::CHECK_NAMESPACE) != target.protected_names().is_some() {
            return Err(Refused::Taken(crate::CHECK_NAMESPACE.to_owned()));
        }
        self.targets.register(target)?;
        Ok(self)
    }

    /// The closed list of protected checks, when the namespace `check` has its target.
    #[must_use]
    pub fn protected_names(&self) -> Option<&[&'static str]> {
        self.targets
            .get(crate::CHECK_NAMESPACE)
            .and_then(<dyn CallTarget>::protected_names)
    }

    /// Whether the namespace of `call` has a target.
    #[must_use]
    pub fn has(&self, call: &CallRef) -> bool {
        self.targets.get(call.namespace()).is_some()
    }

    /// Whether the call goes to a target that asks a decision.
    #[must_use]
    pub fn decides(&self, call: &CallRef) -> bool {
        self.targets
            .get(call.namespace())
            .is_some_and(<dyn CallTarget>::asks_decision)
    }

    /// The target of a call.
    ///
    /// # Errors
    /// `unknown-command`: no target for the namespace; the step is refused, never skipped.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    pub fn of(&self, call: &CallRef) -> Result<&dyn CallTarget, Refusal> {
        self.targets.get(call.namespace()).ok_or_else(|| {
            Refusal::saying(
                &kinds::UNKNOWN_COMMAND,
                "no target for the namespace of this call",
            )
        })
    }
}
