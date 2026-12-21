//! Pattern: Interpreter – the runner reads the Serverless Workflow task keys of a workflow and does what each key says, one object per key.
//!
//! Interface slice (WR-1c, order 1c of CUT-object-layer): types, traits and docs; every body that carries a rule is `todo!()`
//! until the advisors have reviewed the traits (CLAUDE.md §7a.1). Nothing runs yet.
//!
//! * **Client side, no rights.** A [`Runner`] runs a chosen workflow under the CALLER'S OWN link (`fs_interfaces::object::Dispatch`),
//!   so the receiving door stamps the caller. It holds no permit, picks no profile and cannot widen anything (§7a.3: rights stay in the door).
//! * **One vocabulary.** The runner interprets ONLY the task keys that `fs-workflow` reads (`data/step-kinds.txt`): `call`, `do`,
//!   `switch` in the first slice. [`Task`] is the ONE trait, one object per key, found in ONE [`TaskRegistry`] by the key name; a
//!   key without an object is refused before the run starts (fail closed), never skipped. A new key is a new object, never a new match.
//! * **Decisions are asked of operators, never inline.** A confirmation is a `call` of an operator ([`CallTarget`]) followed by a
//!   `switch` on its [`Answer`]; `Open` is never `Yes`: the run reports [`RunOutcome::Waiting`] and does not act.
//! * **Reused, not repeated:** `Dispatch`, `Command`, `Applied`, `Refusal`, `Value`, `Keyed`, `Registry`, `Budget`, `Trail`, `KindName`,
//!   `CommandKey` (`fs-interfaces`); `Answer`, `Pending`, `Ruling` (`fs-kernel-decision`); `Workflow`, `Step`, `StepId`, `StepKindWord`,
//!   `CallRef` (`fs-workflow`).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod call_target;
mod importer;
mod outcome;
mod run;
mod runner;
mod source;
mod task;
mod task_registry;
mod task_step;

#[cfg(feature = "conformance")]
pub mod kit;

pub use call_target::{CallTarget, CallTargets, Called, Calling};
pub use importer::{Imported, Importer, ShippedLayer};
pub use outcome::{RunOutcome, RunReport, StepTrace};
pub use run::{Answers, Run};
pub use runner::Runner;
pub use source::{ActionBinding, WorkflowSource};
pub use task::{Running, Task, TaskOutcome, World};
pub use task_registry::{TaskRegistry, UnknownTask};
pub use task_step::{Case, Next, TaskStep};

pub use fs_kernel_decision::Answer;
