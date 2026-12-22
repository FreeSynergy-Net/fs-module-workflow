//! Pattern: Decorator (over a call target) – marks a target as an operator: it ASKS a decision, so its answer can be `No` or `Open`.

use fs_kernel_interfaces::module::Value;
use fs_kernel_interfaces::object::{Dispatch, Keyed};
use fs_workflow::CallRef;

use crate::{CallTarget, Calling};

/// Pattern: Decorator – the namespace of an operator. The operator itself (a module's decision, a person's answer) is the `inner`
/// target; this object only gives it its namespace and the one fact the plan check needs: `asks_decision() = true`, so a `switch`
/// must read the answer before any command runs. An operator cannot be registered WITHOUT that fact.
pub struct OperatorTarget {
    namespace: &'static str,
    inner: Box<dyn CallTarget>,
}

impl OperatorTarget {
    /// The operator `inner` under `namespace`.
    #[must_use]
    pub fn new(namespace: &'static str, inner: Box<dyn CallTarget>) -> Self {
        Self { namespace, inner }
    }
}

impl Keyed for OperatorTarget {
    fn key(&self) -> &'static str {
        self.namespace
    }
}

impl CallTarget for OperatorTarget {
    fn call<'a>(
        &'a self,
        call: &'a CallRef,
        with: &'a [Value],
        link: &'a dyn Dispatch,
    ) -> Calling<'a> {
        self.inner.call(call, with, link)
    }

    fn asks_decision(&self) -> bool {
        true
    }
}
