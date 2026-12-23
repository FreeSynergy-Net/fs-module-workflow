//! The link of a run: the host makes it, the adapter only uses it.
//!
//! Pattern: Port – the host holds the door of its modules (`Guarded::connect_run` makes the connection of ONE run, its profile put
//! into the context by the receiving end); the adapter asks for that link and runs the plan over it. The adapter never builds a
//! context, a seat or a permit.
//!
//! Pattern: Adapter – [`GuardedRunLinks`] is the real port: the in-process link of a run on a [`Guarded`] door (`Guarded::run_link`).

use std::rc::Rc;

use fs_kernel_interfaces::module::ModuleCore;
use fs_kernel_interfaces::object::Dispatch;
use fs_rpc::{Guarded, Run};

/// Makes the link of a started run.
pub trait RunLinks {
    /// The link every command of `run` goes out on (one budget for all of them).
    fn link(&self, run: Rc<Run>) -> Box<dyn Dispatch + '_>;
}

/// The link of a run over a guarded door: the seat is made from the run ALONE (its person, a bot, its initiator as the door stamped it
/// at the first run, its profile and its one shared budget), with no caller. It never builds a seat or a permit itself, and a run that
/// is ended ([`Run::end`]) gets a link that refuses everything.
pub struct GuardedRunLinks<M: ModuleCore>(Guarded<M>);

impl<M: ModuleCore> GuardedRunLinks<M> {
    /// The links of the runs started at `door`.
    #[must_use]
    pub fn over(door: Guarded<M>) -> Self {
        Self(door)
    }
}

impl<M: ModuleCore + 'static> RunLinks for GuardedRunLinks<M> {
    fn link(&self, run: Rc<Run>) -> Box<dyn Dispatch + '_> {
        Box::new(self.0.run_link(&run))
    }
}
