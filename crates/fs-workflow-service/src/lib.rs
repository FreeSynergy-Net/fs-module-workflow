//! `fs-workflow-service`: the workflow module as a service (one process per person) over fs-rpc. It reads the flow files of
//! a folder at its start (transitional truth, cut section 5) and serves the kinds `workflows` and `steps` READ ONLY through
//! the form source: the list (`rows@1.2.0`), one workflow (`single-record@1.3.0`) and its steps as cards in the columns person,
//! AI, machine and other (`cards-in-columns@1.4.0`). The only commands are the two reads `workflow.list` and `workflow.get`, answered by the door through these forms (no handler of the module, no second read path); no create, update, delete, run or trigger.
//!
//! Rights: owner only, as the person module, until the group module delivers group rights (known limit, README). The library
//! takes NOTHING from its process: the composition root (`main.rs`) hands it one start value.
//!
//! Pattern: Facade - this file only declares modules and re-exports.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]
// `Refusal` is the one refusal type of the contract.
#![allow(clippy::result_large_err)]

mod args;
mod cards;
mod catalog_file;
mod column;
mod core;
mod describe;
mod family;
mod library;
mod names;
mod owner;
mod pages;
mod record;
mod rows;
mod sample;
mod search;
mod start;
mod status;

pub use args::{SOURCES_WORD, take_sources};
pub use catalog_file::{read_type_catalog, type_catalog_bytes, type_registry};
pub use column::Column;
pub use core::WorkflowCore;
pub use describe::{STEP, StepType, WORKFLOW, WorkflowType};
pub use library::{Library, Sources};
pub use names::{
    FORM_CARDS, FORM_RECORD, FORM_ROWS, KIND_OBJECT, KIND_STEPS, KIND_WORKFLOWS, LEVEL, PROGRAM,
    PROVIDER, SCOPE_WORKFLOW, SEARCH_LEAF,
};
pub use owner::{StandInOwner, sample_owner};
pub use sample::sample_library;
pub use start::{WorkflowModule, door, read_forms, started_line};
