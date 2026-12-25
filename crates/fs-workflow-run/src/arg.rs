//! Pattern: Strategy (a growing set of argument sources behind ONE trait) – where one `with` value of a `call` step comes from.
//!
//! Only a run a PERSON started may read input (the door's `Initiator::Person`; `Ai`, `Module`, `Unknown` and no stamp are refused).
//!
//! The kinds: [`Literal`] (the text in the flow file) and [`Input`] (a field of the run's subject, `${ .input.<field> }`). A new source
//! (a step result, `set`) is a new object behind [`ArgSource`], never another arm of a `match`. A resolved value is DATA: it is passed on as
//! it is and never read again as a reference (F6); the log and the `Debug` of an argument name the reference, never the value (F4).

use std::fmt;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Initiator, Refusal, Value, kinds};

use crate::{Results, Subject};
use fs_workflow::StepId;
use fs_workflow::{FieldName, InputRef};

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

/// Pattern: Strategy – one kind of argument source.
pub trait ArgSource: fmt::Debug + Send + Sync {
    /// The text of the argument.
    ///
    /// # Errors
    /// `bad-arguments`: the source has nothing to give (a field the subject does not have). `forbidden`: the initiator may not read it.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    fn resolve(&self, from: &Sources<'_>) -> Result<String, Refusal>;

    /// The source as it is written (a reference, never a resolved value): what logs and `Debug` show.
    fn shown(&self) -> String;

    /// The text of a literal, `None` for every other source (a reference is never a literal): the typed answer a writer asks instead of
    /// reading `shown()` or `Debug` text.
    fn literal(&self) -> Option<&str> {
        None
    }

    /// How many input references this source is (0 for a literal): the count a profile limits per step.
    fn references(&self) -> usize {
        0
    }

    /// The step whose result this source reads, if it reads one (the start check demands that step dominates the reader).
    fn context_step(&self) -> Option<&StepId> {
        None
    }
}

/// Pattern: Strategy – the text written in the flow file.
#[derive(Debug)]
pub struct Literal(pub String);

impl ArgSource for Literal {
    fn resolve(&self, _from: &Sources<'_>) -> Result<String, Refusal> {
        Ok(self.0.clone())
    }

    fn shown(&self) -> String {
        self.0.clone()
    }

    fn literal(&self) -> Option<&str> {
        Some(&self.0)
    }
}

/// Pattern: Strategy – a field of the run's subject.
#[derive(Debug)]
pub struct Input(pub InputRef);

impl ArgSource for Input {
    fn resolve(&self, from: &Sources<'_>) -> Result<String, Refusal> {
        if from.initiator != Some(Initiator::Person) {
            return Err(Refusal::saying(
                &kinds::FORBIDDEN,
                "a run that no person started takes no input reference",
            ));
        }
        let field: &FieldName = self.0.field();
        from.subject
            .field_text(field.as_str())
            .map(str::to_owned)
            .ok_or_else(|| {
                Refusal::saying(
                    &kinds::BAD_ARGUMENTS,
                    &format!("the run has no input field `{}`", field.as_str()),
                )
            })
    }

    fn shown(&self) -> String {
        self.0.to_string()
    }

    fn references(&self) -> usize {
        1
    }
}

/// Pattern: Value Object – one `with` argument: its name and where its value comes from.
#[derive(Clone)]
pub struct Arg {
    path: String,
    source: Arc<dyn ArgSource>,
}

impl Arg {
    /// The argument `path` = the literal `text`.
    #[must_use]
    pub fn literal(path: &str, text: &str) -> Self {
        Self::from_source(path, Literal(text.to_owned()))
    }

    /// The argument `path` = the input field `reference` names.
    #[must_use]
    pub fn input(path: &str, reference: InputRef) -> Self {
        Self::from_source(path, Input(reference))
    }

    /// The argument `path` from any source.
    #[must_use]
    pub fn from_source(path: &str, source: impl ArgSource + 'static) -> Self {
        Self {
            path: path.to_owned(),
            source: Arc::new(source),
        }
    }

    /// The name of the argument.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The text of a literal argument; `None` for an input or context reference (the typed answer, never a parse of `Debug` text).
    #[must_use]
    pub fn literal_text(&self) -> Option<&str> {
        self.source.literal()
    }

    /// The text the source shows for itself (a reference as it is written); the canonical bytes of a plan take it for a non-literal.
    #[must_use]
    pub(crate) fn shown(&self) -> String {
        self.source.shown()
    }

    /// How many input references it is.
    #[must_use]
    pub fn references(&self) -> usize {
        self.source.references()
    }

    /// The step whose result the argument reads, if it reads one.
    #[must_use]
    pub fn context_step(&self) -> Option<&StepId> {
        self.source.context_step()
    }

    /// The argument `path` = a field an earlier step reported.
    #[must_use]
    pub fn context(path: &str, reference: fs_workflow::ContextRef) -> Self {
        Self::from_source(path, crate::Context(reference))
    }

    /// The argument with its value.
    ///
    /// # Errors
    /// As [`ArgSource::resolve`].
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    pub fn resolve(&self, from: &Sources<'_>) -> Result<Value, Refusal> {
        self.source
            .resolve(from)
            .map(|text| Value::new(&self.path, &text))
    }
}

impl fmt::Debug for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} = {}", self.path, self.source.shown())
    }
}

impl PartialEq for Arg {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.source.shown() == other.source.shown()
    }
}

impl Eq for Arg {}
