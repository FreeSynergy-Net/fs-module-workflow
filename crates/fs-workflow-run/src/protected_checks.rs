//! Pattern: Port + Strategy – the PROTECTED CHECKS a workflow may call by a fixed name, and the rule that a flow of a kind cannot leave one out.
//!
//! A workflow text is written by the repo it governs, so a check that protects OTHERS must not be removable by that text. The checks are
//! compiled steps of the tool repos; this crate knows only the port [`ProtectedChecks`], handed in at the composition root, and the reserved
//! namespace [`CHECK_NAMESPACE`]: `verify-signature:1@check` calls the check `verify-signature`. A flow never defines a check (no target of
//! that namespace can be registered but a [`CheckTarget`]); an unknown name is refused when the plan is read and again when it runs; a check
//! that says `No` stops the run (its refusal), it is never an answer a `switch` can catch.

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{Refusal, Value, kinds};
use fs_kernel_interfaces::object::{Dispatch, Keyed};
use fs_workflow::CallRef;

use crate::{Answer, CallTarget, Called, Calling, Plan, UnknownTask};

/// The namespace of the protected checks in a call (`<check>:<version>@check`). Only a [`CheckTarget`] may hold it.
pub const CHECK_NAMESPACE: &str = "check";

/// The protected checks of the tool repos, as the runner sees them: a closed list of names and one way to run one.
///
/// A check answers `Ok` for a yes. A no is the check's own refusal; the runner stops the run with it.
pub trait ProtectedChecks: Send + Sync {
    /// The closed list of names (kebab words). A name that is not here is no check.
    fn names(&self) -> &[&'static str];

    /// Runs the check `name` (one of [`ProtectedChecks::names`]) with the typed values of the step.
    fn run<'a>(&'a self, name: &'a str, with: &'a [Value]) -> Calling<'a>;
}

/// Pattern: Adapter – the call target of the namespace `check` over the port.
pub struct CheckTarget {
    checks: Box<dyn ProtectedChecks>,
}

impl CheckTarget {
    /// The target over `checks`.
    #[must_use]
    pub fn new(checks: Box<dyn ProtectedChecks>) -> Self {
        Self { checks }
    }
}

impl Keyed for CheckTarget {
    fn key(&self) -> &'static str {
        CHECK_NAMESPACE
    }
}

impl CallTarget for CheckTarget {
    fn call<'a>(
        &'a self,
        call: &'a CallRef,
        with: &'a [Value],
        _link: &'a dyn Dispatch,
    ) -> Calling<'a> {
        let name = call.function();
        if !self.checks.names().contains(&name) {
            return Box::pin(async {
                Err(Refusal::saying(
                    &kinds::UNKNOWN_COMMAND,
                    "no protected check of this name",
                ))
            });
        }
        let running = self.checks.run(name, with);
        Box::pin(async move {
            running.await?;
            Ok(Called::answered(Answer::Yes))
        })
    }

    fn protected_names(&self) -> Option<&[&'static str]> {
        Some(self.checks.names())
    }
}

/// Pattern: Value Object – the checks every flow of a KIND must call (data of the tool, closed; a flow may add steps, never drop one).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequiredChecks {
    kinds: BTreeMap<String, Vec<String>>,
}

impl RequiredChecks {
    /// No kind, no rule.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The flow kind `kind` must call each check of `names` (once or more, anywhere in the flow).
    #[must_use]
    pub fn kind(mut self, kind: &str, names: &[&str]) -> Self {
        self.kinds.insert(
            kind.to_owned(),
            names.iter().map(|n| (*n).to_owned()).collect(),
        );
        self
    }

    /// The plan-time check. The KIND is given by the CALLER (the composition root that starts the flow, from what it is starting: a landing, a
    /// library release), never by the flow's own text: a text could name a weaker kind and the digest would not notice. The flow's own key
    /// (`freesynergy.net:flow`) must say the same, so a text that was written for another kind is refused. Every call of the namespace `check`
    /// names a check of the port, and the kind has every check it requires on EVERY path to the end of the flow.
    ///
    /// # Errors
    /// [`UnknownTask::NoCheck`], [`UnknownTask::FlowKindMissing`] (no caller kind, or the flow names none), [`UnknownTask::FlowKindUnknown`],
    /// [`UnknownTask::FlowKindDiffers`], [`UnknownTask::CheckMissing`].
    pub(crate) fn check(
        &self,
        plan: &Plan,
        names: Option<&[&'static str]>,
        caller: Option<&str>,
    ) -> Result<(), UnknownTask> {
        names_only(plan, names)?;
        let dominators = crate::Dominators::of(plan);
        let on_every_path = |wanted: &str| {
            plan.steps.iter().enumerate().any(|(at, step)| {
                step.call.as_ref().is_some_and(|call| {
                    call.namespace() == CHECK_NAMESPACE
                        && call.function() == wanted
                        && dominators.on_every_path(at)
                })
            })
        };
        let Some(kind) = caller else {
            return Err(UnknownTask::FlowKindMissing);
        };
        match &plan.flow {
            None => return Err(UnknownTask::FlowKindMissing),
            Some(wrote) if wrote != kind => {
                return Err(UnknownTask::FlowKindDiffers {
                    given: kind.to_owned(),
                    wrote: wrote.clone(),
                });
            }
            Some(_) => {}
        }
        let Some(required) = self.kinds.get(kind) else {
            return Err(UnknownTask::FlowKindUnknown {
                kind: kind.to_owned(),
            });
        };
        for name in required {
            if !on_every_path(name) {
                return Err(UnknownTask::CheckMissing {
                    kind: kind.to_owned(),
                    name: name.clone(),
                });
            }
        }
        Ok(())
    }
}

/// The part of the plan check that needs no kind: every call of the namespace `check` names a check of the list.
pub(crate) fn names_only(plan: &Plan, names: Option<&[&'static str]>) -> Result<(), UnknownTask> {
    for step in &plan.steps {
        let Some(call) = &step.call else { continue };
        if call.namespace() == CHECK_NAMESPACE
            && !names.is_some_and(|list| list.contains(&call.function()))
        {
            return Err(UnknownTask::NoCheck {
                step: step.id.clone(),
                name: call.function().to_owned(),
            });
        }
    }
    Ok(())
}
