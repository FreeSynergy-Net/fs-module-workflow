//! Pattern: Adapter – the mapping from the bytes of a command to what to start; nothing else happens here.

use fs_core_command::{
    Command, CommandError, Mode, Param, ParamName, Target, WorkflowName, decode,
};
use fs_core_value::{BasicValue as _, CommandWord, ModuleName, ObjectId};

use crate::{ActRefusal, ActStart, DeclaredInput, INPUT_PREFIX, SUBJECT};

fn declares(declared: &[DeclaredInput], name: &str) -> bool {
    declared.iter().any(|d| d.name.as_str() == name)
}

/// Reads the command in `bytes`; `declared` are the inputs of the workflow the command names (include `subject` when the workflow
/// is about a record). The caller finds `declared` from the plan of the workflow named by the command, so it asks first for [`workflow_of`].
///
/// # Errors
/// The [`ActRefusal`] for the first part that does not read.
pub fn read_act(bytes: &[u8], declared: &[DeclaredInput]) -> Result<ActStart, ActRefusal> {
    let command = decode(bytes).map_err(|_: CommandError| ActRefusal::Syntax)?;
    let workflow = match (command.mode(), command.target()) {
        (Mode::Act, Target::Workflow { name }) => name.clone(),
        (Mode::Act, _) => return Err(ActRefusal::NotWorkflow),
        _ => return Err(ActRefusal::NotAct),
    };
    start_of(&command, workflow, declared)
}

/// What an Act names: a workflow, or a word of a module (the start word of a bound workflow).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActTarget {
    /// `fs:workflow/<name>`.
    Workflow(WorkflowName),
    /// `fs:<module>.<word>`: the workflow bound to the word answers.
    Word {
        /// The module.
        module: ModuleName,
        /// The word.
        word: CommandWord,
    },
}

/// The target of an Act, before the workflow is known.
///
/// # Errors
/// [`ActRefusal::Syntax`], [`ActRefusal::NotAct`] or [`ActRefusal::NotWorkflow`] (an object or a program).
pub fn target_of(bytes: &[u8]) -> Result<ActTarget, ActRefusal> {
    let command = decode(bytes).map_err(|_: CommandError| ActRefusal::Syntax)?;
    match (command.mode(), command.target()) {
        (Mode::Act, Target::Workflow { name }) => Ok(ActTarget::Workflow(name.clone())),
        (Mode::Act, Target::Word { module, word }) => Ok(ActTarget::Word {
            module: module.clone(),
            word: word.clone(),
        }),
        (Mode::Act, _) => Err(ActRefusal::NotWorkflow),
        _ => Err(ActRefusal::NotAct),
    }
}

/// Reads an Act on a workflow OR a word, for the `workflow` the caller resolved (a word is resolved by the module's binding first).
///
/// # Errors
/// The [`ActRefusal`] for the first part that does not read.
pub fn read_act_for(
    bytes: &[u8],
    workflow: &WorkflowName,
    declared: &[DeclaredInput],
) -> Result<ActStart, ActRefusal> {
    let command = decode(bytes).map_err(|_: CommandError| ActRefusal::Syntax)?;
    if command.mode() != Mode::Act {
        return Err(ActRefusal::NotAct);
    }
    start_of(&command, workflow.clone(), declared)
}

/// The workflow a command names, before its declared inputs are known.
///
/// # Errors
/// [`ActRefusal::Syntax`], [`ActRefusal::NotAct`] or [`ActRefusal::NotWorkflow`].
pub fn workflow_of(bytes: &[u8]) -> Result<WorkflowName, ActRefusal> {
    let command = decode(bytes).map_err(|_: CommandError| ActRefusal::Syntax)?;
    match (command.mode(), command.target()) {
        (Mode::Act, Target::Workflow { name }) => Ok(name.clone()),
        (Mode::Act, _) => Err(ActRefusal::NotWorkflow),
        _ => Err(ActRefusal::NotAct),
    }
}

fn start_of(
    command: &Command,
    workflow: WorkflowName,
    declared: &[DeclaredInput],
) -> Result<ActStart, ActRefusal> {
    let mut subject = None;
    let mut inputs = Vec::new();
    for (name, value) in command.params() {
        let Param::Text(text) = value else {
            return Err(ActRefusal::ListInput);
        };
        if name.as_str() == SUBJECT {
            if !declares(declared, SUBJECT) {
                return Err(ActRefusal::UndeclaredInput);
            }
            subject = Some(ObjectId::parse(text).map_err(|_| ActRefusal::BadSubject)?);
        } else {
            // An input rides as `input-<name>`: a plain name could meet the subject or a future key of the command. An input called
            // `subject` is `input-subject` and is never the subject (and is refused: the name is the record's).
            let input = name
                .as_str()
                .strip_prefix(INPUT_PREFIX)
                .filter(|input| *input != SUBJECT && declares(declared, input))
                .ok_or(ActRefusal::UndeclaredInput)?;
            inputs.push((
                ParamName::parse(input).map_err(|_| ActRefusal::UndeclaredInput)?,
                text.clone(),
            ));
        }
    }
    let given = |wanted: &DeclaredInput| {
        let wire = if wanted.name.as_str() == SUBJECT {
            SUBJECT.to_owned()
        } else {
            format!("{INPUT_PREFIX}{}", wanted.name)
        };
        command
            .params()
            .iter()
            .any(|(name, _)| name.as_str() == wire)
    };
    if declared.iter().any(|d| d.required && !given(d)) {
        return Err(ActRefusal::MissingInput);
    }
    Ok(ActStart {
        workflow,
        subject,
        inputs,
    })
}
