//! A runner that answers like the real one, for tests.
//!
//! Pattern: Fake (Test Double) of [`RunWorkflow`]: the door is a [`FakeDoor`]; the seat is fixed when the runner is made (it stands
//! for the seat the door stamped on the connection); what the steps would say is scripted per workflow.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use fs_kernel_types::{CheckedName, CommandWord};

use crate::{
    FakeDoor, Refused, RunHandle, RunInput, RunReport, RunStarter, RunWorkflow, Seat, StartRequest,
    WorkflowName,
};

/// What the steps of a workflow answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scripted {
    /// The run ends well.
    Done(CommandWord),
    /// A step refuses with this code and these params.
    Refuses(CommandWord, Vec<(CommandWord, String)>),
    /// A step waits for a person.
    Waits(CommandWord),
}

/// The door, the connection's seat and a script.
pub struct FakeRunner {
    door: FakeDoor,
    connection: Seat,
    script: RefCell<HashMap<WorkflowName, Scripted>>,
    started: Cell<usize>,
    last_input: RefCell<Option<RunInput>>,
}

impl FakeRunner {
    /// A runner over `door` for a connection the door stamped as `connection`; a workflow with no script ends `Done` with `done`.
    #[must_use]
    pub fn new(door: FakeDoor, connection: Seat) -> Self {
        Self {
            door,
            connection,
            script: RefCell::default(),
            started: Cell::new(0),
            last_input: RefCell::default(),
        }
    }

    /// Say what the steps of `workflow` answer.
    pub fn script(&self, workflow: WorkflowName, answer: Scripted) {
        self.script.borrow_mut().insert(workflow, answer);
    }

    /// How many runs were really started (a refusal or a question is not counted).
    #[must_use]
    pub fn runs_started(&self) -> usize {
        self.started.get()
    }

    /// The input of the last run that was started.
    #[must_use]
    pub fn last_input(&self) -> Option<RunInput> {
        self.last_input.borrow().clone()
    }

    fn word(text: &str) -> CommandWord {
        CommandWord::parse(text).expect("a word")
    }

    /// The seat the door sees: the connection's own, or a person's seat inside the run `within` (only a person's connection can
    /// be inside a run).
    fn seat(&self, within: Option<&RunHandle>) -> Seat {
        match (within, &self.connection) {
            (Some(handle), Seat::Person) => Seat::InRun(handle.clone()),
            _ => self.connection.clone(),
        }
    }

    /// The code of a refusal of the door: each reason keeps its own word.
    fn code(refused: &Refused) -> CommandWord {
        Self::word(match refused {
            Refused::Forbidden("unknown-run") => "unknown-run",
            Refused::Forbidden("run-start-not-listed") => "run-start-not-listed",
            Refused::TooDeep => "too-deep",
            _ => "forbidden",
        })
    }
}

impl RunStarter for FakeRunner {
    fn start(&self, by: &Seat, request: &StartRequest) -> Result<crate::RunLink, Refused> {
        self.door.start(by, request)
    }

    fn may_start(&self, by: &Seat, request: &StartRequest) -> Result<(), Refused> {
        self.door.may_start(by, request)
    }
}

// The fake answers at once; the port is async because the real adapter awaits the door.
impl RunWorkflow for FakeRunner {
    #[allow(clippy::unused_async_trait_impl)]
    async fn run(
        &self,
        request: &StartRequest,
        input: &RunInput,
        within: Option<&RunHandle>,
    ) -> RunReport {
        if let Err(refused) = self.door.start(&self.seat(within), request) {
            return RunReport::Refused {
                code: Self::code(&refused),
                params: Vec::new(),
            };
        }
        self.started.set(self.started.get() + 1);
        *self.last_input.borrow_mut() = Some(input.clone());
        match self.script.borrow().get(request.workflow()) {
            None => RunReport::Done {
                result: None,
                code: Self::word("done"),
            },
            Some(Scripted::Done(code)) => RunReport::Done {
                result: None,
                code: code.clone(),
            },
            Some(Scripted::Refuses(code, params)) => RunReport::Refused {
                code: code.clone(),
                params: params.clone(),
            },
            Some(Scripted::Waits(step)) => RunReport::Waiting { step: step.clone() },
        }
    }

    #[allow(clippy::unused_async_trait_impl)]
    async fn may_run(
        &self,
        request: &StartRequest,
        within: Option<&RunHandle>,
    ) -> Result<(), Refused> {
        // The rule: `may_run` is for persons, as at the real door: the door's own book answers first (a handle it does not know is
        // `unknown-run`), a known run's seat is refused by itself, and a clearance is asked only for a person.
        if let Some(handle) = within {
            return Err(if self.door.knows(handle) {
                Refused::Forbidden("may-run-is-for-persons")
            } else {
                Refused::Forbidden("unknown-run")
            });
        }
        self.door.may_start(&self.seat(None), request)
    }
}
