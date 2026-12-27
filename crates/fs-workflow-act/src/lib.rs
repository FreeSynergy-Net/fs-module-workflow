//! Pattern: Adapter (the one door from the command to a start) – reads the Act `Command` of a workflow and says what to start.
//!
//! The starter hands the workflow host the canonical bytes of ONE command (`fs-command/1`): `Mode::Act` on `Target::Workflow`, with sorted
//! TEXT parameters. This file is the whole mapping and nothing else happens here: it does not start a run, ask the door or touch a record.
//! Fail closed: every part that does not read as expected is a refusal with a stable code, never a guess.
//!
//! * The command must be an Act on a workflow (a Render, a word, an object or a program is not for this host).
//! * Every parameter must be `subject` or an input the workflow DECLARES, written `input-<name>` (the names its plan reads as `.input.<name>`); an undeclared one is refused,
//!   so a parameter never reaches a step by accident. The values stay text: the command a step calls types them.
//! * `subject` (the record the action is about) is a parameter like any other, with one more rule: its value must be an object id.

mod act_refusal;
mod act_start;
mod declared_input;
mod read;
mod subject;

pub use act_refusal::ActRefusal;
pub use act_start::ActStart;
pub use declared_input::DeclaredInput;
pub use read::{ActTarget, read_act, read_act_for, target_of, workflow_of};
pub use subject::subject_name;

/// The name of the parameter that names the record an action is about.
pub const SUBJECT: &str = "subject";

/// The prefix of the parameter of an input: the input `title` rides as `input-title`.
pub const INPUT_PREFIX: &str = "input-";
