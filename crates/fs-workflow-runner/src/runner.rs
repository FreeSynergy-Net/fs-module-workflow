//! Pattern: Facade over the Interpreter – the one object a host starts a run through; it holds no rights and no state.

use fs_core_command::{Command, CommandAnswer, Mode, Param, ParamName, Target};
use fs_core_value::{BasicType, BasicValue as _, FieldPath, ModuleName, ObjectId, Reference};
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
        self.check(plan, start)?;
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
    fn check(&self, plan: &RunPlan, start: &ActStart) -> Result<(), StartRefused> {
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

/// Why a command was not made for a step.
enum Unsent {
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
    fn outcome(self) -> StepOutcome {
        match self {
            Self::Bad => StepOutcome::NotSent(StartRefused::BadStep.code()),
            Self::InputMissing => StepOutcome::NotSent(StartRefused::InputMissing.code()),
            Self::SubjectMissing => StepOutcome::NotSent(StartRefused::SubjectMissing.code()),
            Self::Unresolved { code, from, field } => StepOutcome::Unresolved { code, from, field },
        }
    }
}

fn is_secret(answer: &CommandAnswer) -> bool {
    matches!(answer, CommandAnswer::Output(value) if value.kind() == BasicType::Secret)
}

/// A subject id for the check before the run: only the shape of the command matters there.
fn placeholder_id() -> ObjectId {
    ObjectId::parse("0193a5c0-7d3e-7000-8000-000000000000").expect("a fixed id")
}

fn command_of(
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
