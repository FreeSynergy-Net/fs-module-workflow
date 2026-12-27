//! Pattern: Builder – the command of one step, made from the start and the answers of the earlier steps; what cannot be made is a typed reason.

use fs_core_command::{Command, CommandAnswer, Mode, Param, ParamName, Target};
use fs_core_value::{BasicType, BasicValue as _, FieldPath, ObjectId};
use fs_workflow_act::ActStart;

use crate::{ArgSource, CallStep, StartRefused, StepOutcome};

/// Why a command was not made for a step.
pub(crate) enum Unsent {
    /// The step does not make a command (too many or too long arguments).
    Bad,
    /// An input the step reads was not given.
    InputMissing,
    /// The step reads the subject and the start named none.
    SubjectMissing,
    /// A reference into an answer could not be had: `code` is `unresolved-reference` or `secret-in-reference`.
    Unresolved {
        code: &'static str,
        from: u32,
        field: String,
    },
}

impl Unsent {
    /// What the record of the step says.
    pub(crate) fn outcome(self) -> StepOutcome {
        match self {
            Self::Bad => StepOutcome::NotSent(StartRefused::BadStep.code()),
            Self::InputMissing => StepOutcome::NotSent(StartRefused::InputMissing.code()),
            Self::SubjectMissing => StepOutcome::NotSent(StartRefused::SubjectMissing.code()),
            Self::Unresolved { code, from, field } => StepOutcome::Unresolved { code, from, field },
        }
    }
}

pub(crate) fn is_secret(answer: &CommandAnswer) -> bool {
    matches!(answer, CommandAnswer::Output(value) if value.kind() == BasicType::Secret)
}

/// A subject id for the check before the run: only the shape of the command matters there.
pub(crate) fn placeholder_id() -> ObjectId {
    ObjectId::parse("0193a5c0-7d3e-7000-8000-000000000000").expect("a fixed id")
}

pub(crate) fn command_of(
    step: &CallStep,
    start: &ActStart,
    answers: &[CommandAnswer],
) -> Result<Command, Unsent> {
    let mut params: Vec<(ParamName, Param)> = Vec::new();
    for (name, source) in &step.args {
        let value = match source {
            ArgSource::Literal(text) => text.clone(),
            ArgSource::Input(input) => start
                .inputs
                .iter()
                .find(|(given, _)| given == input)
                .map(|(_, text)| text.clone())
                .ok_or(Unsent::InputMissing)?,
            ArgSource::Subject => start
                .subject
                .as_ref()
                .map(ToString::to_string)
                .ok_or(Unsent::SubjectMissing)?,
            ArgSource::Step { earlier, field } => read_answer(*earlier, field, answers)?,
        };
        params.push((name.clone(), Param::Text(value)));
    }
    let target = Target::Word {
        module: step.module.clone(),
        word: step.word.clone(),
    };
    Command::new(Mode::Act, target, params).map_err(|_| Unsent::Bad)
}

/// The text of one field of the answer of the step at `earlier`. An id answer (`Record`, `Object`) has the one field `id`; an output
/// answer has the one field `value`, and only when its kind is not a secret: a secret never becomes the text of a command.
/// Anything else is unresolved, never an empty text.
fn read_answer(
    earlier: usize,
    field: &FieldPath,
    answers: &[CommandAnswer],
) -> Result<String, Unsent> {
    let unresolved = |code: &'static str| Unsent::Unresolved {
        code,
        from: u32::try_from(earlier + 1).unwrap_or(u32::MAX),
        field: field.to_string(),
    };
    let mut segments = field.segments();
    let (Some(only), None) = (segments.next(), segments.next()) else {
        return Err(unresolved("unresolved-reference"));
    };
    match (answers.get(earlier), only) {
        (Some(CommandAnswer::Record(id) | CommandAnswer::Object(id)), "id") => Ok(id.to_string()),
        (Some(CommandAnswer::Output(value)), "value") => {
            if value.kind() == BasicType::Secret {
                Err(unresolved("secret-in-reference"))
            } else {
                Ok(value.text().to_owned())
            }
        }
        _ => Err(unresolved("unresolved-reference")),
    }
}
