//! Pattern: Fake (Test Double) – a link that records what is sent through it, and call targets that use it or answer by script.

use std::cell::{Cell, RefCell};

use fs_kernel_decision::Answer;
use fs_kernel_interfaces::module::{Applied, Page, PageQuery, Refusal, Value, kinds};
use fs_kernel_interfaces::object::{
    Command, CommandKey, Dispatch, Keyed, KindName, Node, Reply, TreeAsk,
};
use fs_kernel_types::CheckedName;
use fs_kernel_types::WorkflowName;
use fs_workflow::{CallRef, StepId, Workflow};

use crate::{CallTarget, CallTargets, Called, Calling, Reading, WorkflowSource};

/// Pattern: Fake – a `Dispatch` that notes every command key it was given and refuses from the `refuse_from`-th send on (0 = never).
#[derive(Default)]
pub struct FakeLink {
    /// The command keys that reached the link, in order (a refused one too).
    pub sent: RefCell<Vec<String>>,
    /// Refuse the n-th send (counted from 1) and every one after it; 0 = never.
    pub refuse_from: Cell<usize>,
}

impl Dispatch for FakeLink {
    fn send(&self, command: Command) -> Reply<'_, Applied> {
        self.sent.borrow_mut().push(command.what.command);
        let refuse =
            self.refuse_from.get() != 0 && self.sent.borrow().len() >= self.refuse_from.get();
        Box::pin(async move {
            if refuse {
                Err(Refusal::saying(&kinds::FORBIDDEN, "the door refuses"))
            } else {
                Ok(Applied::default())
            }
        })
    }

    fn page<'a>(&'a self, _kind: &'a KindName, _query: PageQuery) -> Reply<'a, Page> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "page")) })
    }

    fn tree(&self, _ask: TreeAsk) -> Reply<'_, Node> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "tree")) })
    }
}

/// Pattern: Fake – the target of the namespace `fs`: sends the function of the call as a command through the caller's link.
pub struct LinkTarget;

impl Keyed for LinkTarget {
    fn key(&self) -> &'static str {
        "fs"
    }
}

impl CallTarget for LinkTarget {
    fn call<'a>(
        &'a self,
        call: &'a CallRef,
        _with: &'a [Value],
        link: &'a dyn Dispatch,
    ) -> Calling<'a> {
        Box::pin(async move {
            let kind = KindName::parse("Object").expect("a kind name");
            let key = CommandKey::parse(call.function()).expect("a command key");
            link.send(Command::new(kind, "Create", &key))
                .await
                .map(Called::applied)
        })
    }
}

/// Pattern: Fake – an operator that answers by script; its namespace is the answer (`yes`, `no`, `open`).
pub struct AskTarget(pub Answer);

impl Keyed for AskTarget {
    fn key(&self) -> &'static str {
        match self.0 {
            Answer::Yes => "yes",
            Answer::No => "no",
            Answer::Open => "open",
        }
    }
}

impl CallTarget for AskTarget {
    fn asks_decision(&self) -> bool {
        true
    }

    fn call<'a>(
        &'a self,
        _call: &'a CallRef,
        _with: &'a [Value],
        _link: &'a dyn Dispatch,
    ) -> Calling<'a> {
        Box::pin(async move {
            Ok(match self.0 {
                Answer::Open => Called::open(fs_kernel_decision::Pending::missing(
                    fs_kernel_decision::Needed::of(fs_kernel_decision::NeedKey::fixed("confirm")),
                )),
                answer => Called::answered(answer),
            })
        })
    }
}

/// The targets the rows use: `fs`, `yes`, `no`, `open`.
///
/// # Panics
/// Never: the four namespaces are distinct.
#[must_use]
pub fn targets() -> CallTargets {
    let mut targets = CallTargets::new();
    targets.register(Box::new(LinkTarget)).expect("distinct");
    for answer in [Answer::Yes, Answer::No, Answer::Open] {
        targets
            .register(Box::new(AskTarget(answer)))
            .expect("distinct");
    }
    targets
}

/// A source that knows no workflow.
pub struct NoSource;

impl WorkflowSource for NoSource {
    fn workflow<'a>(&'a self, _name: &'a WorkflowName) -> Reading<'a, Option<Workflow>> {
        Box::pin(async { Ok(None) })
    }
}

/// A step id from text.
///
/// # Panics
/// On an invalid id: a bug of the row.
#[must_use]
pub fn id(text: &str) -> StepId {
    StepId::parse(text).expect("a step id")
}

/// A call from text (`function:1.0.0@namespace`).
///
/// # Panics
/// On an invalid call: a bug of the row.
#[must_use]
pub fn call(text: &str) -> CallRef {
    CallRef::parse(text).expect("a call")
}
