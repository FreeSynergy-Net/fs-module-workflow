//! The fixture shared by the switch rows: a target `rec` that reports typed fields, and a link that can refuse the n-th command.

#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use fs_kernel_interfaces::module::{Applied, Value};
use fs_kernel_interfaces::object::{Budget, Dispatch, Keyed, ProfileRef, STEPS};
use fs_workflow::FieldName;
use fs_workflow::{CallRef, MetadataValue, Workflow};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::MemoryRunStore;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{AskTarget, FakeLink, LinkTarget, NoSource};
use fs_workflow_run::{
    CallTarget, CallTargets, Called, Calling, Plan, RunOutcome, Runner, StepResult, TaskRegistry,
};

const HEAD: &str =
    "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: ctx\n  version: 0.0.1\ndo:\n";

pub fn parsed(steps: &str) -> Workflow {
    Walker
        .walk(&format!("{HEAD}{steps}"), "ctx.yaml")
        .expect("a workflow")
        .workflow
}

pub fn name(text: &str) -> FieldName {
    FieldName::parse(text).expect("a field name")
}

/// Reports `out` (text), `n` (whole) and `f` (flag) on every call and notes the arguments it was given.
#[derive(Default)]
pub struct Reporter(RefCell<Vec<(String, String)>>);

pub struct Shared(Rc<Reporter>, Option<Rc<MemoryRunStore>>);

impl Keyed for Shared {
    fn key(&self) -> &'static str {
        "rec"
    }
}

impl CallTarget for Shared {
    fn call<'a>(&'a self, _c: &'a CallRef, w: &'a [Value], _l: &'a dyn Dispatch) -> Calling<'a> {
        self.0
            .0
            .borrow_mut()
            .extend(w.iter().map(|v| (v.path.clone(), v.text.clone())));
        if let Some(store) = &self.1 {
            // how many records the store holds at the moment this command is sent
            let held = store
                .first()
                .and_then(|id| store.get(&id))
                .map_or(0, |h| h.steps.len());
            self.0
                .0
                .borrow_mut()
                .push(("stored".into(), held.to_string()));
        }
        Box::pin(async {
            let result = StepResult::none()
                .with(name("out"), MetadataValue::Text("hello".into()))
                .and_then(|r| r.with(name("n"), MetadataValue::Whole(3)))
                .and_then(|r| r.with(name("f"), MetadataValue::Flag(true)))
                .expect("distinct names");
            Ok(Called::applied(Applied::default()).with_result(result))
        })
    }
}

/// What a run ended with and the arguments the `rec` target saw.
pub type Run = (RunOutcome, Vec<(String, String)>);

pub fn run_it(steps: &str, counters: &[(&str, u64)]) -> Run {
    run_with(steps, counters, 0).0
}

/// One run over the fixture, with options (a store, a look at the store when a command is sent).
pub struct Setup<'a> {
    steps: &'a str,
    counters: &'a [(&'a str, u64)],
    refuse_from: usize,
    store: Option<Rc<MemoryRunStore>>,
    peek: bool,
    about: fs_workflow_run::RunAbout,
}

impl<'a> Setup<'a> {
    pub fn new(steps: &'a str, counters: &'a [(&'a str, u64)]) -> Self {
        Self {
            steps,
            counters,
            refuse_from: 0,
            store: None,
            peek: false,
            about: fs_workflow_run::RunAbout::default(),
        }
    }

    /// The link refuses the n-th command (counted from 1) and every one after it.
    pub fn refuse_from(mut self, n: usize) -> Self {
        self.refuse_from = n;
        self
    }

    /// Keep the history in `store`.
    pub fn store(mut self, store: Rc<MemoryRunStore>) -> Self {
        self.store = Some(store);
        self
    }

    /// The run is about what `about` says (kept in the origin of the stored run).
    #[allow(dead_code)]
    pub fn about(mut self, about: fs_workflow_run::RunAbout) -> Self {
        self.about = about;
        self
    }

    /// The `rec` target notes how many records the store holds when its command is sent.
    pub fn peek_store(mut self) -> Self {
        self.peek = true;
        self
    }

    pub fn run(self) -> Run {
        self.run_sent().0
    }

    pub fn run_sent(self) -> (Run, Vec<String>) {
        let plan = Plan::read(&parsed(self.steps)).expect("a plan");
        let registry = TaskRegistry::standard();
        let rec = Rc::new(Reporter::default());
        let mut targets = CallTargets::new();
        let peek = if self.peek { self.store.clone() } else { None };
        targets
            .register(Box::new(Shared(rec.clone(), peek)))
            .expect("one");
        targets.register(Box::new(LinkTarget)).expect("one");
        targets
            .register(Box::new(AskTarget(fs_kernel_decision::Answer::Open)))
            .expect("one");
        let link = FakeLink::default();
        link.refuse_from.set(self.refuse_from);
        let mut all = vec![(STEPS, 10)];
        all.extend(self.counters.iter().copied());
        let runner = Runner::new(&registry, &targets, &link, &NoSource, Budget::of(all));
        let runner = runner.started_about(self.about.clone());
        let runner = match &self.store {
            Some(store) => runner.with_store(
                &**store,
                ProfileRef::named("run.profile").expect("a profile"),
            ),
            None => runner,
        };
        let report = block_on(runner.run_plan(&plan));
        let got = rec.0.borrow().clone();
        let sent = link.sent.borrow().clone();
        ((report.outcome, got), sent)
    }
}

/// Runs with a link that refuses the n-th command (0 = never); returns the outcome, the arguments the `rec` target saw and the
/// command keys that reached the link.
pub fn run_with(steps: &str, counters: &[(&str, u64)], refuse_from: usize) -> (Run, Vec<String>) {
    let mut setup = Setup::new(steps, counters);
    setup.refuse_from = refuse_from;
    setup.run_sent()
}
