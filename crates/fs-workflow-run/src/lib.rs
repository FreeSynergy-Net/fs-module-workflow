//! Pattern: Interpreter – the runner reads the Serverless Workflow task keys of a workflow and does what each key says, one object per key.
//!
//! Slice S1 of order 1c (CUT-object-layer): the interpreter for `call`, `do`, `switch` over any `Dispatch`; the importer (S3) is `StoreImporter`. The trait line of advisor 1 is applied (flat steps, one target per namespace, own wins over shipped).
//!
//! * **Client side, no rights.** A [`Runner`] runs a chosen workflow under the CALLER'S OWN link (`fs_kernel_interfaces::object::Dispatch`),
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

mod arg;
mod binding;
mod call_target;
mod call_task;
mod case_test;
mod command_target;
mod context_ref;
mod decision_guard;
mod do_task;
mod dominance;
mod importer;
mod input_ref;
mod layer;
mod layer_store;
mod namespaces;
mod operator_target;
mod outcome;
mod plan_canonical;
mod record_codec;
mod record_run_store;
mod resolved_source;
mod result;
mod run;
mod run_records;
mod run_store;
mod runner;
mod set_part;
mod set_task;
mod shipped_files;
mod source;
mod step_source;
mod store_importer;
mod strict_decide;
mod strict_shape;
mod subject;
mod switch_task;
mod task;
mod task_registry;
mod task_step;
mod writer_role;

#[cfg(feature = "conformance")]
pub mod kit;

pub use arg::{Arg, ArgSource, Input, Literal, Sources};
pub use call_target::{CallTarget, CallTargets, Called, Calling};
pub use call_task::CallTask;
pub use case_test::{Compare, Mismatch, TEST_TERMS, Test};
pub use command_target::CommandTarget;
pub use context_ref::{Context, ContextRef};
pub use do_task::DoTask;
pub use dominance::Dominators;
pub use importer::{Imported, Importer, Importing};
pub use input_ref::{FIELD_NAME_MAX, FieldName, InputRef};
pub use layer::{OwnLayer, SHIPPED_VERSION_MAX, ShippedLayer, ShippedVersion, WorkflowRecord};
pub use layer_store::{LayerStore, OwnLayerWriter, Stored};
pub use namespaces::{Namespace, Sort, namespaces};
pub use operator_target::OperatorTarget;
pub use outcome::{RunOutcome, RunReport, StepTrace};
pub use plan_canonical::UnknownKind;
pub use record_run_store::RecordRunStore;
pub use resolved_source::ResolvedSource;
pub use result::{
    RESERVED_ANSWER, RESULT_FIELD_BYTES, RESULT_FIELDS, RESULT_RUN_BYTES, Results, StepResult,
};
pub use run::{Answers, Run};
pub use run_records::{
    Given, Held, NewRecord, Op, RUN_KIND, RecordName, RunRecords, STEP_KIND, Stamp, StoredRecord,
};
pub use run_store::{
    RunHistory, RunId, RunOrigin, RunState, RunStore, StepEnd, StepRecord, WorkflowDigest,
};
pub use runner::{REFERENCES, Runner};
pub use set_part::{SetPart, SetValue};
pub use set_task::SetTask;
pub use shipped_files::{ShippedFiles, shipped_from_dir};
pub use source::{ActionBinding, Reading, WorkflowSource};
pub use store_importer::StoreImporter;
pub use strict_decide::{Decision, NoVerdict, decide_strict};
pub use strict_shape::{STRICT_STEPS_CEILING, ShapeRefusal, check_strict};
pub use subject::{RECORD_FIELD, RecordRef, Subject};
pub use switch_task::SwitchTask;
pub use task::{Running, Task, TaskOutcome, World};
pub use task_registry::{TaskRegistry, UnknownTask};
pub use task_step::{Case, Next, Plan, TaskStep};
pub use writer_role::WriterRole;

pub use fs_kernel_decision::Answer;
