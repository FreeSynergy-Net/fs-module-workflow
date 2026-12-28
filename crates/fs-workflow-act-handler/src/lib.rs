//! The handler of the Act path: one verified call carries one command, the owner passes, the runner starts, the answer is `Object(run id)`.
//!
//! Order of a call (fail closed at every step, the first refusal ends it):
//! 1. the [`Gate`] (the door's owner rule and the write grant) judges the verified call, before the bytes are read;
//! 2. the command is read ([`fs_workflow_act::workflow_of`], then the declared inputs of that workflow, then [`fs_workflow_act::read_act`]);
//! 3. the [`Starter`] starts the run and names it; the answer is `Object(run id)`.
//!
//! Pattern: Chain of Responsibility over ports (gate, workflows, starter); the handler holds no rights and no run state.

mod answer;
mod gate;
mod handler;
mod ports;

pub use gate::Gate;
pub use handler::ActHandler;
pub use ports::{Resolved, StartRefused, Starter, Workflows};
