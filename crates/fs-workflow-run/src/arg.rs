//! Pattern: Interpreter – reading the value of one `with` argument out of a run.
//!
//! Only a run a PERSON started may read input (the door's `Initiator::Person`; `Ai`, `Module`, `Unknown` and no stamp are refused). The
//! SHAPE of an argument (`fs_workflow::Arg`) is data; this file holds only how a run answers it. A resolved value is DATA: it is passed on
//! as it is and never read again as a reference (F6); the log and the `Debug` of an argument name the reference, never the value (F4).

use fs_kernel_interfaces::module::{Initiator, Refusal, Value, kinds};
use fs_workflow::{Arg, ArgValue, MetadataValue};

use crate::{Results, Subject};

/// What an argument may read: the subject of the run and who started it.
#[derive(Clone, Copy, Debug)]
pub struct Sources<'a> {
    /// What the run is about.
    pub subject: &'a Subject,
    /// Who started it, as the host handed it in; `None` = nobody said, which refuses (fail closed).
    pub initiator: Option<Initiator>,
    /// What the steps that ran reported.
    pub results: &'a Results,
}

/// The argument with its value.
///
/// # Errors
/// `bad-arguments`: the source has nothing to give (a field the subject or the step did not report). `forbidden`: the initiator may not
/// read input.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn resolve(arg: &Arg, from: &Sources<'_>) -> Result<Value, Refusal> {
    let text = match arg.value() {
        ArgValue::Literal(text) => text.clone(),
        ArgValue::Input(reference) => {
            if from.initiator != Some(Initiator::Person) {
                return Err(Refusal::saying(
                    &kinds::FORBIDDEN,
                    "a run that no person started takes no input reference",
                ));
            }
            let field = reference.field();
            from.subject
                .field_text(field.as_str())
                .map(str::to_owned)
                .ok_or_else(|| {
                    Refusal::saying(
                        &kinds::BAD_ARGUMENTS,
                        &format!("the run has no input field `{}`", field.as_str()),
                    )
                })?
        }
        ArgValue::Context(reference) => {
            let gone = || {
                Refusal::saying(
                    &kinds::BAD_ARGUMENTS,
                    &format!(
                        "step `{}` reported no field `{}` (yet)",
                        reference.step(),
                        reference.field().as_str()
                    ),
                )
            };
            let value = from
                .results
                .of(reference.step())
                .and_then(|result| result.get(reference.field()))
                .ok_or_else(gone)?;
            match value {
                MetadataValue::Text(text) => text.clone(),
                MetadataValue::Whole(whole) => whole.to_string(),
                MetadataValue::Flag(flag) => flag.to_string(),
                _ => return Err(gone()),
            }
        }
        // a kind of value this runner does not know is refused, never guessed (fail closed)
        _ => {
            return Err(Refusal::saying(
                &kinds::BAD_ARGUMENTS,
                "an argument of a kind this runner does not read",
            ));
        }
    };
    Ok(Value::new(arg.path(), &text))
}
