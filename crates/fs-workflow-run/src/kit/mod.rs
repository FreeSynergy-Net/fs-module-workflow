//! Pattern: Conformance Kit – the rows every registry of task objects must pass, with the fakes they run over.
//!
//! The rows take the [`TaskRegistry`](crate::TaskRegistry) of the implementor and run plans over a fake link
//! ([`fake::FakeLink`]); a row panics with its name when it fails. The import rows take the importer and the store it works over.

mod consent_book;
pub mod exec;
pub mod fake;
mod installer_seat;
mod memory_run_records;
mod memory_run_store;
mod memory_store;
mod rows;
mod rows_flow;
mod rows_guard;
mod rows_import;
mod rows_writer;

pub use consent_book::ConsentBook;
pub use installer_seat::InstallerSeat;
pub use memory_run_records::MemoryRunRecords;
pub use memory_run_store::MemoryRunStore;
pub use memory_store::MemoryStore;
pub use rows::{
    every_standard_key_has_object, registry_fails_closed, run_holds_no_rights, task_key_is_standard,
};
pub use rows_flow::{
    call_refusal_stops_run, do_runs_in_order, open_is_never_yes, switch_routes_by_answer,
};
pub use rows_guard::decision_needs_switch;
pub use rows_import::{
    import_empty_own_is_shipped, import_keeps_foreign_and_body, import_keeps_own_layer,
    import_refuses_a_run, import_unchanged_is_unchanged,
};
pub use rows_writer::{
    writer_installer_refreshes_shipped_only, writer_nobody_else_writes, writer_person_writes_own,
};
