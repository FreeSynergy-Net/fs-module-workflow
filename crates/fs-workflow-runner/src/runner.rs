//! Pattern: Facade over the Interpreter – the one object a host starts a run through; it holds no rights and no state.

use fs_core_command::{Command, CommandAnswer, Mode, Param, ParamName, Target};
use fs_core_value::{ModuleName, ObjectId, Reference};
use fs_workflow_act::ActStart;

use crate::{
    ArgSource, CallStep, CommandDeclarations, Link, Origin, RunHeader, RunLog, RunPlan, RunState,
    StepOutcome, StepRecord, Wire, WireError,
};

/// Why a run was not begun (nothing was sent and, except for `log`, nothing was written).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    /// A step reads an input the start did not give.
    InputMissing,
    /// A step reads the subject and the start named none.
    SubjectMissing,
    /// A step calls a word its module does not declare.
    WordUndeclared,
    /// A step does not make a command (too many or too long arguments).
    BadStep,
    /// The log refused the header.
    Log(&'static str),
}

impl StartRefused {
    /// The stable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InputMissing => "input-missing",
            Self::SubjectMissing => "subject-missing",
            Self::WordUndeclared => "word-undeclared",
            Self::BadStep => "step-bad",
            Self::Log(code) => code,
        }
    }
}

/// What a run came to: its id (the header's object) and where it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunReport {
    /// The run, as an object.
    pub run: ObjectId,
    /// `Done`, or `Refused` at the first step that was.
    pub state: RunState,
}

/// Runs plans over a wire, a log and the declarations.
pub struct Runner<W, L, D> {
    wire: W,
    log: L,
    declarations: D,
}

impl<W, L, D> Runner<W, L, D> {
    /// A runner over its three ports.
    #[must_use]
    pub const fn new(wire: W, log: L, declarations: D) -> Self {
        Self {
            wire,
            log,
            declarations,
        }
    }
}

impl<W, L, D> Runner<W, L, D> {
    /// The wire (a test reads what it saw).
    #[must_use]
    pub const fn wire(&self) -> &W {
        &self.wire
    }

    /// The log (a test reads what it saw).
    #[must_use]
    pub const fn log(&self) -> &L {
        &self.log
    }
}

impl<W, L: RunLog, D: CommandDeclarations> Runner<W, L, D> {
    /// Runs `plan` for `start`, ordered by the principal of `call`; every step goes over the connection the wire opens for that principal.
    ///
    /// # Errors
    /// [`StartRefused`] when the plan cannot be run as asked; then nothing was sent. A step that is refused is NOT an error here: the
    /// run exists and its report says `Refused`.
    pub fn run<O: Origin>(
        &self,
        call: &O,
        plan: &RunPlan,
        start: &ActStart,
    ) -> Result<RunReport, StartRefused>
    where
        W: Wire<O>,
    {
        let commands = self.commands(plan, start)?;
        let principal = call.principal();
        let header = RunHeader {
            workflow: plan.workflow().clone(),
            digest: plan.digest().clone(),
            initiator: principal.clone(),
        };
        let run = self
            .log
            .begin(&header)
            .map_err(|refused| StartRefused::Log(refused.0))?;
        let run_ref = Reference::parse(&format!("urn:uuid:{run}")).ok();
        let mut links: Vec<(ModuleName, W::Link)> = Vec::new();
        let last = commands.len();
        for (index, (step, command)) in plan.steps().iter().zip(&commands).enumerate() {
            let answered = self
                .link_for(&mut links, &step.module, run_ref.as_ref(), call)
                .and_then(|link| link.send(command));
            let (outcome, stop) = match answered {
                Ok(CommandAnswer::Refused(refusal)) => {
                    (StepOutcome::Answered(CommandAnswer::Refused(refusal)), true)
                }
                Ok(answer) => (StepOutcome::Answered(answer), false),
                Err(error) => (StepOutcome::NotSent(error.0), true),
            };
            let state = if stop {
                RunState::Refused
            } else if index + 1 == last {
                RunState::Done
            } else {
                RunState::Running
            };
            let record = record_of(index, step, outcome);
            if self.log.step_done(&run, &record, state).is_err() {
                return Ok(RunReport {
                    run,
                    state: RunState::Refused,
                });
            }
            if stop {
                return Ok(RunReport { run, state });
            }
        }
        Ok(RunReport {
            run,
            state: RunState::Done,
        })
    }

    /// The open connection to `module`, opened once per run.
    fn link_for<'a, O>(
        &self,
        links: &'a mut Vec<(ModuleName, W::Link)>,
        module: &ModuleName,
        run: Option<&Reference>,
        origin: &O,
    ) -> Result<&'a W::Link, WireError>
    where
        W: Wire<O>,
    {
        if let Some(at) = links.iter().position(|(name, _)| name == module) {
            return Ok(&links[at].1);
        }
        let run = run.ok_or(WireError("run-reference-bad"))?;
        let link = self.wire.connect(module, run, origin)?;
        links.push((module.clone(), link));
        Ok(&links[links.len() - 1].1)
    }

    fn commands(&self, plan: &RunPlan, start: &ActStart) -> Result<Vec<Command>, StartRefused> {
        plan.steps()
            .iter()
            .map(|step| {
                self.declarations
                    .declaration(&step.module, &step.word)
                    .ok_or(StartRefused::WordUndeclared)?;
                command_of(step, start)
            })
            .collect()
    }
}

fn record_of(index: usize, step: &CallStep, outcome: StepOutcome) -> StepRecord {
    StepRecord {
        position: u32::try_from(index + 1).unwrap_or(u32::MAX),
        module: step.module.clone(),
        word: step.word.clone(),
        outcome,
    }
}

fn command_of(step: &CallStep, start: &ActStart) -> Result<Command, StartRefused> {
    let mut params: Vec<(ParamName, Param)> = Vec::new();
    for (name, source) in &step.args {
        let value = match source {
            ArgSource::Literal(text) => text.clone(),
            ArgSource::Input(input) => start
                .inputs
                .iter()
                .find(|(given, _)| given == input)
                .map(|(_, text)| text.clone())
                .ok_or(StartRefused::InputMissing)?,
            ArgSource::Subject => start
                .subject
                .as_ref()
                .map(ToString::to_string)
                .ok_or(StartRefused::SubjectMissing)?,
        };
        params.push((name.clone(), Param::Text(value)));
    }
    let target = Target::Word {
        module: step.module.clone(),
        word: step.word.clone(),
    };
    Command::new(Mode::Act, target, params).map_err(|_| StartRefused::BadStep)
}
