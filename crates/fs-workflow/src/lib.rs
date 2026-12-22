//! Pattern: Value Object + Composite – the kinds `Workflow` and `Step` of the workflow module and the checked words they are made of.
//!
//! No IO, no service, no importer (later crates). Reuses the released objects: `CheckedName`, `Text`, `MultilineText`, `ObjectName`
//! (`fs-types`), `ProfileRef` (`fs-interfaces`), `ActorKindKey` (`fs-actor-kinds`), `MediaType` (`fs-kernel-formats`). The kinds
//! are declared in `commands.toml` (`[[kinds]]`, both extend `Object`); this crate holds the same shape as values.
//!
//! The step type is `fs_workflow::Step`; `fs_actor_kinds::Step` is a different thing and is not re-exported here.

mod actor_type;
mod body;
mod call_ref;
mod foreign;
mod foreign_reason;
mod gate_name;
mod metadata;
mod problem;
mod shown;
mod step;
mod step_actor;
mod step_id;
mod step_kind_word;
mod words;
mod workflow;
mod workflow_name;

pub use actor_type::ActorType;
pub use body::Body;
pub use call_ref::{CALL_PART_MAX, CallRef};
pub use foreign::Foreign;
pub use foreign_reason::{FOREIGN_REASON_MAX, ForeignReason};
pub use gate_name::{GATE_NAME_MAX, GateName};
pub use metadata::{METADATA_KEY_MAX, Metadata, MetadataKey, MetadataValue};
pub use problem::WorkflowProblem;
pub use shown::Shown;
pub use step::Step;
pub use step_actor::StepActor;
pub use step_id::{STEP_ID_MAX, StepId};
pub use step_kind_word::StepKindWord;
pub use workflow::Workflow;
#[allow(deprecated)]
pub use workflow_name::{WORKFLOW_NAME_MAX, WorkflowName};
