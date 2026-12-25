//! Pattern: Builder – a [`Flow`] as the stored objects: the `Workflow` with its typed steps, and the shipped layer the install keeps.
//!
//! The short form is the shipped text, the objects are the truth (paper short form to objects, option A): every part of a step goes into
//! its typed field (`with`, `body`, `cases`, `set`, `then`), nothing is written back as text into `foreign`. What a data file never says is
//! derived here: the title from the name (`workflow.title.<name>`), and the facts of a step (actor, actor type, kind, gate) from the
//! namespace of its call (the facts column of the runner's namespace table; a `switch` is the machine's).

use fs_kernel_types::{BasicValue as _, CheckedName as _, Text};
use fs_workflow::{MetadataKey, MetadataValue, Shown, Step, StepKindWord, Workflow};
use fs_workflow_run::{ShippedLayer, TaskStep, derive_facts, switch_facts};

use crate::flow::Flow;
use crate::short_toml::{FlowProblem, problem};

/// The document keys of the binding, in the order the objects keep them.
const BINDING_KEYS: [&str; 4] = [
    "freesynergy.net:for",
    "freesynergy.net:kind",
    "freesynergy.net:word",
    "freesynergy.net:variant",
];

impl Flow {
    /// The flow as the stored workflow object.
    ///
    /// # Errors
    /// [`FlowProblem`]: a call whose namespace the namespace table does not list (its step has no facts and no target), a task key
    /// outside the standard, a derived title or a binding key that is no valid text, or two steps with one id.
    pub fn workflow(&self) -> Result<Workflow, FlowProblem> {
        let name = &self.plan.name;
        let title = Text::parse(&format!("workflow.title.{}", name.as_str()))
            .map_err(|_| problem("the title derived from the name is no text"))?;
        let mut workflow = Workflow::new(name.clone(), Shown::Imported(title));
        let binding = &self.plan.binding;
        let values = [
            &binding.program,
            &binding.kind,
            &binding.word,
            &binding.variant,
        ];
        for (key, value) in BINDING_KEYS.iter().zip(values) {
            if let Some(value) = value {
                let key = MetadataKey::parse(key)
                    .ok_or_else(|| problem(format!("the key `{key}` is no metadata key")))?;
                workflow.metadata = std::mem::take(&mut workflow.metadata)
                    .with(key, MetadataValue::Text(value.clone()));
            }
        }
        for each in &self.plan.steps {
            workflow
                .add_step(step(each)?)
                .map_err(|_| problem(format!("step `{}` is there twice", each.id)))?;
        }
        Ok(workflow)
    }

    /// The flow as the shipped layer the install keeps: the workflow object and the version the file says.
    ///
    /// # Errors
    /// The refusals of [`Flow::workflow`].
    pub fn shipped_layer(&self) -> Result<ShippedLayer, FlowProblem> {
        Ok(ShippedLayer {
            workflow: self.workflow()?,
            version: self.version.clone(),
        })
    }
}

fn step(each: &TaskStep) -> Result<Step, FlowProblem> {
    let place = format!("step `{}`", each.id);
    let mut step = Step::new(each.id.clone());
    step.kind_word = Some(
        StepKindWord::parse(each.key.as_str())
            .map_err(|_| problem(format!("{place}: the task key is not in the standard")))?,
    );
    match &each.call {
        Some(call) => derive_facts(&mut step, call).map_err(|namespace| {
            problem(format!(
                "{place}: the namespace `{namespace}` is not listed, so the step has no facts and no target"
            ))
        })?,
        None => switch_facts(&mut step),
    }
    step.call.clone_from(&each.call);
    step.with.clone_from(&each.with);
    step.body.clone_from(&each.body);
    step.cases.clone_from(&each.cases);
    step.set.clone_from(&each.set);
    step.then.clone_from(&each.then);
    Ok(step)
}
