//! Pattern: Adapter – the plan of the smallest runner read from the rows of a workflow object.
//!
//! One place, no second reading path: a workflow runs only when every row reads as a plain sequence of `call` steps. Anything else is
//! refused BY NAME (never run as something smaller): an unread part, a task other than `call`, a jump, a `case` or `member` row, a
//! reference to the answer of an earlier step (this runner keeps no answers), a step id twice, an `end` before the last step.

use std::collections::HashSet;

use fs_core_command::ParamName;
use fs_core_value::{CheckedName as _, ContextRef, Reference};

use crate::plan::{ArgSource, CallStep, PlanDigest, PlanError, RunPlan};
use crate::rows::{FlowRow, PlanRows, SourceRow, StepRow};

/// Why the rows are not a plan of the smallest runner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadRefused {
    /// An `unread` row names a part of a step the importer could not read.
    Unread {
        /// The step.
        step: String,
        /// The part.
        part: String,
    },
    /// A task key this runner does not run.
    NotRunnable {
        /// The step.
        step: String,
        /// The task key.
        task: String,
    },
    /// A `goto`, an `end` before the last step, or `case` and `member` rows: flow this runner does not have.
    Flow {
        /// The step the flow starts at, or an empty text for the rows of branches.
        step: String,
    },
    /// An argument reads the answer of a step that is not before its own step (a later step, the step itself, or an id the workflow
    /// does not have): the plan does not read (`forward-reference`).
    ForwardReference {
        /// The step the argument belongs to.
        step: String,
    },
    /// A step id that comes twice.
    DuplicateStep(String),
    /// A call step without a module or without a word.
    NoTarget(String),
    /// An argument row of a step the workflow does not have, or a name twice in one call.
    BadArgument(String),
    /// No step, or too many.
    Plan(PlanError),
    /// The initiator is an AI seat or a bot and the plan calls a word only a person may start (`human_only`, or `ai_forbidden` for an
    /// AI seat): the whole plan is refused (`initiator-refused`).
    InitiatorRefused {
        /// The 1-based position of the first step that bars the initiator.
        position: u32,
        /// Its word.
        word: fs_core_value::CommandWord,
    },
}

impl ReadRefused {
    /// The stable code of the refusal (the wire shows it).
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Unread { .. } => "plan-unread",
            Self::NotRunnable { .. } => "plan-not-runnable",
            Self::Flow { .. } => "plan-flow",
            Self::ForwardReference { .. } => "forward-reference",
            Self::DuplicateStep(_) => "plan-duplicate-step",
            Self::NoTarget(_) => "plan-no-target",
            Self::BadArgument(_) => "plan-bad-argument",
            Self::Plan(_) => "plan-size",
            Self::InitiatorRefused { .. } => "initiator-refused",
        }
    }
}

/// The plan of `rows`.
///
/// # Errors
/// [`ReadRefused`] for the first row that is not a plain call sequence.
pub fn plan_from_rows(rows: &PlanRows) -> Result<RunPlan, ReadRefused> {
    if let Some((step, part)) = rows.unread.first() {
        return Err(ReadRefused::Unread {
            step: step.clone(),
            part: part.clone(),
        });
    }
    if !rows.cases.is_empty() || !rows.tests.is_empty() || rows.members > 0 {
        return Err(ReadRefused::Flow {
            step: String::new(),
        });
    }
    let mut seen = HashSet::new();
    let last = rows.steps.len().saturating_sub(1);
    let mut steps = Vec::with_capacity(rows.steps.len());
    for (at, row) in rows.steps.iter().enumerate() {
        if !seen.insert(row.id.as_str()) {
            return Err(ReadRefused::DuplicateStep(row.id.clone()));
        }
        steps.push(call_step(row, at, at == last, rows)?);
    }
    if let Some(stray) = rows
        .arguments
        .iter()
        .find(|argument| !seen.contains(argument.step.as_str()))
    {
        return Err(ReadRefused::BadArgument(stray.step.clone()));
    }
    let plan =
        RunPlan::new(rows.name.clone(), digest_of(rows), steps).map_err(ReadRefused::Plan)?;
    Ok(rows
        .program
        .clone()
        .map_or(plan.clone(), |program| plan.for_program(program)))
}

fn call_step(
    row: &StepRow,
    at: usize,
    last: bool,
    rows: &PlanRows,
) -> Result<CallStep, ReadRefused> {
    let arguments = &rows.arguments;
    if row.task != "call" {
        return Err(ReadRefused::NotRunnable {
            step: row.id.clone(),
            task: row.task.clone(),
        });
    }
    match (&row.flow, last) {
        (FlowRow::Continue, _) | (FlowRow::End, true) => {}
        _ => {
            return Err(ReadRefused::Flow {
                step: row.id.clone(),
            });
        }
    }
    let (Some(module), Some(word)) = (row.module.clone(), row.word.clone()) else {
        return Err(ReadRefused::NoTarget(row.id.clone()));
    };
    let mut args = Vec::new();
    for argument in arguments.iter().filter(|argument| argument.step == row.id) {
        if args
            .iter()
            .any(|(name, _): &(fs_core_command::ParamName, ArgSource)| *name == argument.name)
        {
            return Err(ReadRefused::BadArgument(row.id.clone()));
        }
        let source = match &argument.source {
            SourceRow::Literal(text) => ArgSource::Literal(text.clone()),
            SourceRow::Context(ContextRef::Subject) => ArgSource::Subject,
            SourceRow::Context(ContextRef::Input(name)) => ArgSource::Input(
                ParamName::parse(name.as_str())
                    .map_err(|_| ReadRefused::BadArgument(row.id.clone()))?,
            ),
            SourceRow::Context(ContextRef::Step { step, field }) => {
                let earlier = rows.steps[..at]
                    .iter()
                    .position(|candidate| candidate.id == step.as_str())
                    .ok_or_else(|| ReadRefused::ForwardReference {
                        step: row.id.clone(),
                    })?;
                ArgSource::Step {
                    earlier,
                    field: field.clone(),
                }
            }
        };
        args.push((argument.name.clone(), source));
    }
    Ok(CallStep { module, word, args })
}

/// The digest of the rows: the canonical bytes below, hashed. Equal rows give equal bytes on every build; changing a name, an argument,
/// a source, the order or any key of the binding (program, kind, word, variant) changes it.
fn digest_of(rows: &PlanRows) -> PlanDigest {
    use sha2::{Digest as _, Sha256};
    let mut out = Vec::new();
    let mut put = |text: &str| {
        out.extend_from_slice(&u32::try_from(text.len()).unwrap_or(u32::MAX).to_be_bytes());
        out.extend_from_slice(text.as_bytes());
    };
    put("fs-workflow-rows/4");
    put(rows.name.as_str());
    put(rows
        .program
        .as_ref()
        .map_or("", |program| fs_core_value::CheckedName::as_str(program)));
    // The whole binding decides what a plan acts on, so it is in the digest; a presence mark keeps absent and empty apart.
    for (mark, value) in [("k", &rows.kind), ("w", &rows.word), ("v", &rows.variant)] {
        put(&format!("{mark}:{}", u8::from(value.is_some())));
        put(value.as_deref().unwrap_or(""));
    }
    for row in &rows.steps {
        put(&row.id);
        put(&row.task);
        put(&row
            .module
            .as_ref()
            .map_or_else(String::new, ToString::to_string));
        put(&row
            .word
            .as_ref()
            .map_or_else(String::new, ToString::to_string));
        put(&format!("{:?}", row.flow));
        // A presence mark, so an absent operator and an empty one never write the same bytes.
        put(if row.operator.is_some() { "o:1" } else { "o:0" });
        put(row.operator.as_deref().unwrap_or(""));
        put(if row.seat.is_some() { "s:1" } else { "s:0" });
        put(&row
            .seat
            .as_ref()
            .map_or_else(String::new, Reference::canonical));
        for argument in rows
            .arguments
            .iter()
            .filter(|argument| argument.step == row.id)
        {
            put(argument.name.as_str());
            put(&match &argument.source {
                SourceRow::Literal(text) => format!("l:{text}"),
                SourceRow::Context(reference) => format!("c:{}", reference.text()),
            });
        }
    }
    PlanDigest::of(&Sha256::digest(&out))
}
