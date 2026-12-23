//! Pattern: Adapter in a Registry – the short TOML form of a workflow file (CUT-workflow-short-form.md, floors 1-15).
//!
//! One module [`short_toml`] holds the reader and the writer over ONE key table, so they cannot drift apart. Both work on the typed
//! shapes of `fs-workflow-run` (`Plan`, `TaskStep`, ...): the short form produces the SAME `Plan` as the Serverless Workflow importer.

pub mod short_toml;
