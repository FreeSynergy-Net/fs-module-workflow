//! Reading a call step into the one command.
//!
//! Pattern: Interpreter - the step table is walked once, the call text read by its one scanner, every argument given one of three shapes
//! (a text, a list of texts, a reference to the context); every refusal is named.

use fs_core_command::{Command, Mode, Param, ParamList, ParamName, Target};
use toml::Value;

use crate::call::CallText;
use fs_core_value::ContextRef;

use crate::context::scan_reference;
use crate::error::{Problem, WorkflowError};

/// The longest step text read, in bytes (the largest legal command is 64 KiB).
pub const STEP_MAX: usize = 64 * 1024;

/// One argument as written: a value, or a reference that the run resolves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    /// A text or a list of texts.
    Literal(Param),
    /// A reference to a field of an earlier step.
    Context(ContextRef),
}

/// A call step: what it calls and with which arguments, in the order written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallStep {
    call: CallText,
    args: Vec<(ParamName, Arg)>,
}

/// Reads one call step: a TOML table with `call = "function:version@namespace"` and, optionally, `with` (a table of arguments).
///
/// # Errors
/// A [`WorkflowError`]: a text over [`STEP_MAX`], no table, an unknown key, a missing or ill-formed call, a name in `with` that is no
/// parameter name, an argument that is neither a text, a list of texts nor a reference, an item that is no text, an empty item or a
/// bound of the command.
pub fn read_call_step(text: &str) -> Result<CallStep, WorkflowError> {
    if text.len() > STEP_MAX {
        return Err(WorkflowError::new(Problem::StepTooLong));
    }
    let table: toml::Table =
        toml::from_str(text).map_err(|_| WorkflowError::new(Problem::NotToml))?;
    if let Some(key) = table
        .keys()
        .find(|k| !matches!(k.as_str(), "call" | "with"))
    {
        return Err(WorkflowError::at(Problem::KeyUnknown, key));
    }
    let call = match table.get("call") {
        Some(Value::String(call)) => CallText::parse(call)?,
        Some(_) => return Err(WorkflowError::at(Problem::CallNotText, "call")),
        None => return Err(WorkflowError::new(Problem::NoCall)),
    };
    let mut args = Vec::new();
    match table.get("with") {
        None => {}
        Some(Value::Table(with)) => {
            for (name_text, value) in with {
                let name = ParamName::parse(name_text)
                    .map_err(|_| WorkflowError::at(Problem::ParamName, name_text))?;
                args.push((name, arg_of(name_text, value)?));
            }
        }
        Some(_) => return Err(WorkflowError::at(Problem::WithNotTable, "with")),
    }
    Ok(CallStep { call, args })
}

fn arg_of(name: &str, value: &Value) -> Result<Arg, WorkflowError> {
    match value {
        Value::String(text) => {
            match scan_reference(text).map_err(|e| WorkflowError::at(e.problem().clone(), name))? {
                Some(reference) => Ok(Arg::Context(reference)),
                None => Ok(Arg::Literal(Param::Text(text.clone()))),
            }
        }
        Value::Array(items) => {
            let mut texts = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Value::String(text) => texts.push(text.clone()),
                    _ => return Err(WorkflowError::at(Problem::ListItemNotText, name)),
                }
            }
            ParamList::new(texts)
                .map(|list| Arg::Literal(Param::List(list)))
                .map_err(|error| WorkflowError::command(error, name))
        }
        _ => Err(WorkflowError::at(Problem::NotTextOrList, name)),
    }
}

impl CallStep {
    /// What the step calls.
    #[must_use]
    pub const fn call(&self) -> &CallText {
        &self.call
    }

    /// The arguments in the order written.
    #[must_use]
    pub fn args(&self) -> &[(ParamName, Arg)] {
        &self.args
    }

    /// The command of the step: the call is an act; every reference is asked of `resolve` (the run, in ONE place) and a reference it
    /// cannot answer is refused.
    ///
    /// # Errors
    /// [`Problem::ContextUnresolved`], or a bound of the command.
    pub fn command(
        &self,
        resolve: impl Fn(&ContextRef) -> Option<Param>,
    ) -> Result<Command, WorkflowError> {
        let mut params = Vec::with_capacity(self.args.len());
        for (name, arg) in &self.args {
            let param = match arg {
                Arg::Literal(param) => param.clone(),
                Arg::Context(reference) => resolve(reference)
                    .ok_or_else(|| WorkflowError::at(Problem::ContextUnresolved, name.as_str()))?,
            };
            params.push((name.clone(), param));
        }
        let target = Target::Word {
            module: self.call.module().clone(),
            word: self.call.word().clone(),
        };
        Command::new(Mode::Act, target, params).map_err(|error| WorkflowError::command(error, ""))
    }
}
