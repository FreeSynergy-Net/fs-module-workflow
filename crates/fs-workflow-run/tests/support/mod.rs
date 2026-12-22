//! The fixture shared by the switch rows: a target `rec` that reports typed fields, and a link that can refuse the n-th command.

#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use fs_interfaces::module::{Applied, Value};
use fs_interfaces::object::{Budget, Dispatch, Keyed, STEPS};
use fs_workflow::{CallRef, MetadataValue, Workflow};
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{FakeLink, LinkTarget, NoSource};
use fs_workflow_run::{
    CallTarget, CallTargets, Called, Calling, FieldName, Plan, RunOutcome, Runner, StepResult,
    TaskRegistry,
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

pub struct Shared(Rc<Reporter>);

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

/// Runs with a link that refuses the n-th command (0 = never); returns the outcome, the arguments the `rec` target saw and the
/// command keys that reached the link.
pub fn run_with(steps: &str, counters: &[(&str, u64)], refuse_from: usize) -> (Run, Vec<String>) {
    let plan = Plan::read(&parsed(steps)).expect("a plan");
    let registry = TaskRegistry::standard();
    let rec = Rc::new(Reporter::default());
    let mut targets = CallTargets::new();
    targets
        .register(Box::new(Shared(rec.clone())))
        .expect("one");
    targets.register(Box::new(LinkTarget)).expect("one");
    let link = FakeLink::default();
    link.refuse_from.set(refuse_from);
    let mut all = vec![(STEPS, 10)];
    all.extend(counters.iter().copied());
    let report = block_on(
        Runner::new(&registry, &targets, &link, &NoSource, Budget::of(all)).run_plan(&plan),
    );
    let got = rec.0.borrow().clone();
    let sent = link.sent.borrow().clone();
    ((report.outcome, got), sent)
}
