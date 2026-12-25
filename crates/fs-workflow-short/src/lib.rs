//! Pattern: Adapter in a Registry – the short TOML form of a workflow file (CUT-workflow-short-form.md, floors 1-15).
//!
//! [`short_toml`] reads, [`short_write`] writes; both use the same words (the key table of the reader), so they cannot drift apart (a round-trip row proves it). Both work on the typed
//! shapes of `fs-workflow-run` (`Plan`, `TaskStep`, ...): the short form produces the SAME `Plan` as the Serverless Workflow importer, and [`short_objects`] makes the stored `Workflow`
//! object of a flow (typed steps, no generated text).

pub mod flow;

pub mod short_objects;

pub mod short_toml;

pub mod short_write;
