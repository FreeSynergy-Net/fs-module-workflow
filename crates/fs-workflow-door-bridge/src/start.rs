//! Pattern: Adapter – the Act path's two remaining ports over the runner: the declared inputs of a workflow come from its plan, and a
//! start is a run of that plan for the principal of the verified call.

use fs_core_command::WorkflowName;
use fs_core_door_client::Verified;
use fs_core_value::{CommandWord, ModuleName, ObjectId, ProgramName};
use fs_workflow_act::{ActStart, DeclaredInput, subject_name};
use fs_workflow_act_handler::{Resolved, StartRefused as Refused, Starter, Workflows};
use fs_workflow_runner::{ArgSource, CommandDeclarations, RunLog, RunPlan, Runner, Wire};

use crate::Ordered;

/// The plans of the workflows this host knows (the plan reader fills it; here it is only asked).
pub trait Plans {
    /// The plan of a workflow, or `None`.
    fn plan(&self, name: &WorkflowName) -> Option<RunPlan>;
}

/// The workflow a word of a module starts for a caller: the binding of the word, the variant the caller's settings choose, else the
/// declared default (data on the workflow objects; the reader fills it).
pub trait Bindings<V> {
    /// The workflow, or `None` when no workflow is bound to the word.
    fn workflow_for_word(
        &self,
        by: &V,
        module: &ModuleName,
        word: &CommandWord,
    ) -> Option<Resolved>;
}

/// The programs of installed packages that are ACTIVE (the table the package host pushes; a staged list never counts).
pub trait Installed {
    /// Whether the program is in an active list.
    fn is_active(&self, program: &ProgramName) -> bool;
}

/// The refusal code of a start whose program is not installed (any more).
pub const PROGRAM_NOT_INSTALLED: &str = "program-not-installed";

/// A plan bound to a program starts only while the program is active; a plan without one has nothing to check. Read at EVERY start,
/// never cached from the install: a program that was removed or moved ends the start here.
///
/// # Errors
/// The refusal [`PROGRAM_NOT_INSTALLED`].
pub fn check_installed(plan: &RunPlan, installed: &impl Installed) -> Result<(), Refused> {
    match plan.program() {
        Some(program) if !installed.is_active(program) => Err(Refused(PROGRAM_NOT_INSTALLED)),
        _ => Ok(()),
    }
}

/// The declared inputs of a workflow, read from its plan: every input a step uses is required, and so is the subject when a step
/// uses it.
pub struct PlanInputs<P>(pub P);

impl<V, P: Plans + Bindings<V>> Workflows<V> for PlanInputs<P> {
    fn workflow_for_word(
        &self,
        by: &V,
        module: &ModuleName,
        word: &CommandWord,
    ) -> Option<Resolved> {
        self.0.workflow_for_word(by, module, word)
    }

    fn declared_inputs(&self, name: &WorkflowName) -> Option<Vec<DeclaredInput>> {
        let plan = self.0.plan(name)?;
        let mut declared: Vec<DeclaredInput> = Vec::new();
        for step in plan.steps() {
            for (_, source) in &step.args {
                let wanted = match source {
                    ArgSource::Literal(_) | ArgSource::Step { .. } => continue,
                    ArgSource::Input(input) => input.clone(),
                    ArgSource::Subject => subject_name(),
                };
                if !declared.iter().any(|known| known.name == wanted) {
                    declared.push(DeclaredInput::required(wanted));
                }
            }
        }
        Some(declared)
    }
}

/// Starts a run of the plan of the named workflow, ordered by the principal of the verified call.
pub struct RunStart<'a, P, I, W, L, D> {
    plans: P,
    installed: I,
    runner: &'a Runner<W, L, D>,
}

impl<'a, P, I, W, L, D> RunStart<'a, P, I, W, L, D> {
    /// A starter over the plans, the installed programs and the runner.
    #[must_use]
    pub const fn new(plans: P, installed: I, runner: &'a Runner<W, L, D>) -> Self {
        Self {
            plans,
            installed,
            runner,
        }
    }
}

impl<P: Plans, I: Installed, W: for<'a> Wire<Ordered<'a>>, L: RunLog, D: CommandDeclarations>
    Starter<Verified> for RunStart<'_, P, I, W, L, D>
{
    fn start(&self, by: &Verified, what: &ActStart) -> Result<ObjectId, Refused> {
        let plan = self
            .plans
            .plan(&what.workflow)
            .ok_or(Refused("workflow-missing"))?;
        check_installed(&plan, &self.installed)?;
        self.runner
            .run(&Ordered(by), &plan, what)
            .map(|report| report.run)
            .map_err(|refused| Refused(refused.code()))
    }
}

#[cfg(test)]
mod tests {
    use fs_core_command::WorkflowName;
    use fs_core_value::{CheckedName as _, CommandWord, ModuleName, ProgramName};
    use fs_workflow_runner::{CallStep, PlanDigest, RunPlan};

    use super::{Installed, PROGRAM_NOT_INSTALLED, check_installed};

    struct Active(Vec<&'static str>);
    impl Installed for Active {
        fn is_active(&self, program: &ProgramName) -> bool {
            self.0.contains(&program.as_str())
        }
    }

    fn plan() -> RunPlan {
        let step = CallStep {
            module: ModuleName::parse("notes").unwrap(),
            word: CommandWord::parse("create").unwrap(),
            args: Vec::new(),
        };
        RunPlan::new(
            WorkflowName::parse("object.create").unwrap(),
            PlanDigest::of(b"d"),
            vec![step],
        )
        .unwrap()
    }

    #[test]
    fn a_plan_of_an_active_program_starts_and_a_plan_without_a_program_has_nothing_to_check() {
        let program = ProgramName::parse("notes").unwrap();
        assert!(check_installed(&plan().for_program(program), &Active(vec!["notes"])).is_ok());
        assert!(check_installed(&plan(), &Active(vec![])).is_ok());
    }

    #[test]
    fn a_plan_of_a_program_that_is_gone_is_refused_at_every_start() {
        let program = ProgramName::parse("notes").unwrap();
        let bound = plan().for_program(program);
        let refused = check_installed(&bound, &Active(vec!["other"])).unwrap_err();
        assert_eq!(refused.0, PROGRAM_NOT_INSTALLED);
        assert!(check_installed(&bound, &Active(vec!["notes"])).is_ok());
    }
}
