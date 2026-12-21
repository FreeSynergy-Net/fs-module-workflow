//! Pattern: Interpreter (Command objects in a Registry) – ONE object per task key, behind ONE trait.

use std::future::Future;
use std::pin::Pin;

use fs_interfaces::module::Refusal;
use fs_interfaces::object::{Dispatch, Keyed};
use fs_kernel_decision::Pending;

use crate::{CallTargets, Next, Run, TaskRegistry, TaskStep};

/// What one step did.
#[derive(Debug)]
#[must_use]
pub enum TaskOutcome {
    /// Done; the run goes on here.
    Next(Next),
    /// An operator has not answered yet (`Open`): nothing was done, the run waits. Never read as yes.
    Waiting(Pending),
    /// The step was refused (by the door, by an operator, or by the runner's own limits); the run stops.
    Refused(Box<Refusal>),
}

/// A step that is running: a boxed local future (modules run in a `LocalSet`), like `fs_interfaces::object::Reply`.
pub type Running<'a> = Pin<Box<dyn Future<Output = TaskOutcome> + 'a>>;

/// Pattern: Parameter Object – what a task may reach: the caller's link, the call targets and the registry (for `do`, which runs
/// other steps). Nothing here carries rights; a run never reaches further than its caller's own link.
pub struct World<'a> {
    /// The caller's own link; the door behind it stamps the caller.
    pub link: &'a dyn Dispatch,
    /// Where a `call` goes (module command, forms, notification, operator).
    pub targets: &'a CallTargets,
    /// All task objects.
    pub tasks: &'a TaskRegistry,
    /// The steps of the workflow that runs, by id.
    pub steps: &'a [TaskStep],
}

/// Pattern: Interpreter – ONE object per task key of Serverless Workflow 1.0.3 (`call`, `do`, `switch` ...); its [`Keyed::key`] IS the
/// task key. A new key = a new object + one `register`; no existing file changes and there is no `match` over keys.
/// A task holds no state: everything that changes lives in the [`Run`].
pub trait Task: Keyed {
    /// Does what the key says for `step`, writing what it learned into `run`.
    ///
    /// Must not widen rights, must not pick a profile, must not act on an `Open` answer.
    fn run<'a>(&'a self, step: &'a TaskStep, run: &'a mut Run, world: &'a World<'a>)
    -> Running<'a>;
}
