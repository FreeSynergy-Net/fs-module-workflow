//! The link of a run: the host makes it, the adapter only uses it.
//!
//! Pattern: Port – the host holds the door of its modules (`Guarded::connect_run` makes the connection of ONE run, its profile put
//! into the context by the receiving end); the adapter asks for that link and runs the plan over it. The adapter never builds a
//! context, a seat or a permit.

use std::rc::Rc;

use fs_kernel_interfaces::object::Dispatch;
use fs_rpc::Run;

/// Makes the link of a started run.
pub trait RunLinks {
    /// The link every command of `run` goes out on (one budget for all of them).
    fn link(&self, run: Rc<Run>) -> Box<dyn Dispatch + '_>;
}
