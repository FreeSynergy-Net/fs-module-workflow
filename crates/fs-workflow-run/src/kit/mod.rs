//! Pattern: Conformance Kit – the rows every registry of task objects must pass, with the fakes they run over.
//!
//! The rows take the [`TaskRegistry`](crate::TaskRegistry) of the implementor and run plans over a fake link
//! ([`fake::FakeLink`]); a row panics with its name when it fails. Rows that need the importer (S3) are still `todo!()`.

pub mod exec;
pub mod fake;
mod rows;
mod rows_flow;
mod rows_guard;

pub use rows::{
    every_standard_key_has_object, import_keeps_own_layer, registry_fails_closed,
    run_holds_no_rights, task_key_is_standard,
};
pub use rows_flow::{
    call_refusal_stops_run, do_runs_in_order, open_is_never_yes, switch_routes_by_answer,
};
pub use rows_guard::decision_needs_switch;
