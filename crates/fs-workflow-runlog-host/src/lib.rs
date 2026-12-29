//! Pattern: Adapter – the `RunLog` port of the runner onto the object host (one place, no workflow-specific code).
//!
//! The header of a run is made by `module_create` (the state `running`, the workflow name) and every step by `run_step_done`: ONE unit
//! per step, written once, forward only, as the PERSON who started the run (the host checks the person-origin chain and the module key).
//! The adapter keeps the verified call of the starting call for the whole run and asks it for a fresh write grant at every write; a run
//! that outlives the stamp is refused with `stamp-expired` (the door stops or ages the stamp; a stamp lives at most 15 minutes): a long run is limited until the door has a renewable parent stamp, and it ends with that reason, never silently.
//!
//! The runner is synchronous and the host is asynchronous: the adapter drives each word on the runtime handle it was given, so it must be
//! used from a thread that is NOT a runtime worker (a blocking task).

mod log;

pub use log::{Clock, HostRunLog, STAMP_EXPIRED, START_OUT_OF_RANGE, header_columns, run_name};
