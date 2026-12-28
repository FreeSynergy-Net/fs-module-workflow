//! Pattern: Value Object – the typed plan of a workflow on the core line: what the notation readers produce and the runner reads.
//!
//! A [`Plan`] is a flat list of [`TaskStep`]s plus the document keys that bind it ([`PlanBinding`]). Arguments and set parts name where a
//! value comes from through the core `ContextRef` (`.subject`, `.input.<name>`, `.step.<step>.<field>`): the notation spellings
//! (`${ .input.x }` and the like) belong to the readers and writers of the notation package, never to the plan. The plan only holds the
//! SHAPE; judging a test against a run and reading a value out of a run is the runner's work. [`Plan::canonical`] gives the bytes a
//! digest is made of, in one fixed order, versioned by the format name.

mod arg;
mod call_ref;
mod canonical;
mod field_name;
mod next;
mod plan;
mod plan_canonical;
mod set_part;
mod step_answer;
mod step_id;
mod step_kind_word;
mod test_shape;
mod typed_value;

pub use arg::{Arg, ArgValue};
pub use call_ref::{CALL_PART_MAX, CallRef};
pub use canonical::{Canonical, CanonicalOut, UnknownKind};
pub use field_name::{FIELD_NAME_MAX, FieldName};
pub use next::{Case, Next};
pub use plan::{Plan, PlanBinding, TaskStep};
pub use plan_canonical::PLAN_FORMAT;
pub use set_part::{SetPart, SetValue};
pub use step_answer::StepAnswer;
pub use step_id::{STEP_ID_MAX, StepId};
pub use step_kind_word::StepKindWord;
pub use test_shape::{Compare, Test};
pub use typed_value::TypedValue;
