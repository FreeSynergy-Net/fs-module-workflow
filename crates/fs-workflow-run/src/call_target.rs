//! Pattern: Strategy in a Registry – where a `call` goes: a module command, the forms, a notification, an operator.

use std::future::Future;
use std::pin::Pin;

use fs_interfaces::module::{Applied, Refusal, Value};
use fs_interfaces::object::{Dispatch, Keyed, Registry};
use fs_kernel_decision::Answer;
use fs_workflow::CallRef;

/// What a call brought back. A command that was applied is `Yes`; an operator brings its own answer; `Open` is not done and never yes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Called {
    /// The change the door made, if the call was a command.
    pub applied: Option<Applied>,
    /// The answer a `switch` can read.
    pub answer: Answer,
}

/// A call that is on its way: a boxed local future; a refusal is a value, never a panic.
pub type Calling<'a> = Pin<Box<dyn Future<Output = Result<Called, Refusal>> + 'a>>;

/// Pattern: Strategy – one object per kind of target of a `call`, keyed by the namespace of the [`CallRef`] (`fs` = a module
/// command through the caller's link; the forms, the notification module and the operators are further objects).
/// A decision is asked of an operator here, never decided inline; the runner never reads a condition itself.
pub trait CallTarget: Keyed {
    /// Makes the call under `link` (the caller's own); the door or the operator decides.
    fn call<'a>(
        &'a self,
        call: &'a CallRef,
        with: &'a [Value],
        link: &'a dyn Dispatch,
    ) -> Calling<'a>;
}

/// Pattern: Registry – the call targets by namespace.
#[derive(Default)]
pub struct CallTargets {
    targets: Registry<dyn CallTarget>,
}

impl CallTargets {
    /// The target of a call.
    ///
    /// # Errors
    /// `unsupported`: no target is registered for the namespace; the step is refused, never skipped.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    pub fn of(&self, call: &CallRef) -> Result<&dyn CallTarget, Refusal> {
        let _ = (call, &self.targets);
        todo!("WR-S1: find by namespace, else a refusal")
    }
}
