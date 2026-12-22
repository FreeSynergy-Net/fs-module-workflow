//! A runner that answers like the real one, for tests.
//!
//! Pattern: Fake (Test Double) of [`RunWorkflow`]: the door is a [`FakeDoor`]; what the steps would say is scripted per workflow.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use fs_kernel_types::CommandWord;

use crate::{
    FakeDoor, Refused, RunInput, RunReport, RunStarter, RunWorkflow, Seat, StartRequest,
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

/// The door and a script.
pub struct FakeRunner {
    door: FakeDoor,
    script: RefCell<HashMap<WorkflowName, Scripted>>,
    started: Cell<usize>,
    last_input: RefCell<Option<RunInput>>,
}

impl FakeRunner {
    /// A runner over `door`; a workflow with no script ends `Done` with the code `done`.
    #[must_use]
    pub fn new(door: FakeDoor) -> Self {
        Self {
            door,
            script: RefCell::default(),
            started: Cell::new(0),
            last_input: RefCell::default(),
        }
    }

    /// Say what the steps of `workflow` answer.
    pub fn script(&self, workflow: WorkflowName, answer: Scripted) {
        self.script.borrow_mut().insert(workflow, answer);
    }

    /// How many runs were really started (a refused one is not counted).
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
        use fs_kernel_types::CheckedName;
        CommandWord::parse(text).expect("a word")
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

impl RunWorkflow for FakeRunner {
    fn run(&self, by: &Seat, request: &StartRequest, input: &RunInput) -> RunReport {
        if self.door.start(by, request).is_err() {
            return RunReport::Refused {
                code: Self::word("forbidden"),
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
}
