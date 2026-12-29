//! Pattern: Facade over the Interpreter – the one object a host starts a run through; it holds no rights and no state.

use fs_core_command::CommandAnswer;
use fs_core_value::{ModuleName, ObjectId, Reference};
use fs_workflow_act::ActStart;

use crate::command::{Unsent, command_of, is_secret, placeholder_id};
use crate::initiator::first_refused_step;
use crate::{
    CallStep, CommandDeclarations, InitiatorKind, Link, Origin, RunHeader, RunLog, RunPlan,
    RunState, StepOutcome, StepRecord, Wire, WireError,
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
    /// The initiator is an AI seat or a bot and the step at this 1-based position names a word only a person may start.
    InitiatorRefused {
        /// The position of the step.
        position: u32,
    },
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
            Self::InitiatorRefused { .. } => "initiator-refused",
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
        self.check(plan, start, call.kind())?;
        let principal = call.principal();
        let header = RunHeader {
            workflow: plan.workflow().clone(),
            digest: plan.digest().clone(),
            initiator: principal.clone(),
            via: start.via.clone(),
        };
        let run = self
            .log
            .begin(&header)
            .map_err(|refused| StartRefused::Log(refused.0))?;
        let run_ref = Reference::parse(&format!("urn:uuid:{run}")).ok();
        let mut links: Vec<(ModuleName, W::Link)> = Vec::new();
        let last = plan.steps().len();
        let mut answers: Vec<CommandAnswer> = Vec::new();
        for (index, step) in plan.steps().iter().enumerate() {
            let answered = match command_of(step, start, &answers) {
                Ok(command) => self
                    .link_for(&mut links, &step.module, run_ref.as_ref(), call)
                    .and_then(|link| link.send(&command))
                    .map_err(|error| StepOutcome::NotSent(error.0)),
                Err(unsent) => Err(unsent.outcome()),
            };
            let (outcome, stop) = match answered {
                Ok(CommandAnswer::Refused(refusal)) => {
                    (StepOutcome::Answered(CommandAnswer::Refused(refusal)), true)
                }
                Ok(answer) => {
                    // A secret output is kept for the steps that read it (they refuse it) and never written to the record.
                    let kept = if is_secret(&answer) {
                        StepOutcome::SecretWithheld
                    } else {
                        StepOutcome::Answered(answer.clone())
                    };
                    answers.push(answer);
                    (kept, false)
                }
                Err(outcome) => (outcome, true),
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

    /// Everything that can be refused before the first send is refused here: an undeclared word, a missing input or subject, a step that
    /// makes no command. A step reference is checked with a placeholder answer, so the shape of the command is known; its value is
    /// read from the real answer when the step runs.
    fn check(
        &self,
        plan: &RunPlan,
        start: &ActStart,
        initiator: InitiatorKind,
    ) -> Result<(), StartRefused> {
        if let Some((position, _)) = first_refused_step(plan, &self.declarations, initiator) {
            return Err(StartRefused::InitiatorRefused { position });
        }
        let placeholders: Vec<CommandAnswer> = plan
            .steps()
            .iter()
            .map(|_| CommandAnswer::Record(placeholder_id()))
            .collect();
        for step in plan.steps() {
            self.declarations
                .declaration(&step.module, &step.word)
                .ok_or(StartRefused::WordUndeclared)?;
            match command_of(step, start, &placeholders) {
                Ok(_) | Err(Unsent::Unresolved { .. }) => {}
                Err(Unsent::Bad) => return Err(StartRefused::BadStep),
                Err(Unsent::InputMissing) => return Err(StartRefused::InputMissing),
                Err(Unsent::SubjectMissing) => return Err(StartRefused::SubjectMissing),
            }
        }
        Ok(())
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
