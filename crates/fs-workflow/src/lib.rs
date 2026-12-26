//! Pattern: Value Object + Composite – the kinds `Workflow` and `Step` of the workflow module and the checked words they are made of.
//!
//! No IO, no service, no importer (later crates). Reuses the released objects: `CheckedName`, `Text`, `MultilineText`, `ObjectName`
//! (`fs-types`), `ProfileRef` (`fs-interfaces`), `ActorKindKey` (`fs-actor-kinds`), `MediaType` (`fs-kernel-formats`). The kinds
//! are declared in `commands.toml` (`[[kinds]]`, both extend `Object`); this crate holds the same shape as values.
//!
//! The step type is `fs_workflow::Step`; `fs_actor_kinds::Step` is a different thing and is not re-exported here.

mod actor_type;
mod arg;
mod body;
mod call_ref;
mod canonical;
mod context_ref;
mod field_name;
mod foreign;
mod foreign_reason;
mod gate_name;
mod metadata;
mod next;
mod plan;
mod plan_canonical;
mod problem;
mod set_part;
mod shown;
mod step;
mod step_actor;
mod step_answer;
mod step_id;
mod step_kind_word;
mod task_kind;
mod test_shape;
mod words;
mod workflow;

pub use actor_type::ActorType;
pub use arg::{Arg, ArgValue};
pub use body::Body;
pub use call_ref::{CALL_PART_MAX, CallRef};
pub use canonical::{Canonical, CanonicalOut, UnknownKind};
pub use context_ref::ContextRef;
pub use field_name::{FIELD_NAME_MAX, FieldName, InputRef, RESERVED_ANSWER};
pub use foreign::Foreign;
pub use foreign_reason::{FOREIGN_REASON_MAX, ForeignReason};
pub use gate_name::{GATE_NAME_MAX, GateName};
pub use metadata::{METADATA_KEY_MAX, Metadata, MetadataKey, MetadataValue, UNTYPED_NAMES_MAX};
pub use next::{Case, Next};
pub use plan::{Plan, PlanBinding, TaskStep};
pub use problem::WorkflowProblem;
pub use set_part::{SetPart, SetValue};
pub use shown::Shown;
pub use step::Step;
pub use step_actor::StepActor;
pub use step_answer::StepAnswer;
pub use step_id::{STEP_ID_MAX, StepId};
pub use step_kind_word::StepKindWord;
pub use task_kind::TaskKind;
pub use test_shape::{Compare, Test};
pub use workflow::Workflow;
