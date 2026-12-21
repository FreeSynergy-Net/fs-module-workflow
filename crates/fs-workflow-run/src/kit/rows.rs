//! Kit rows about the registry: keys, fail closed, rights.

use fs_interfaces::object::{Budget, STEPS};
use fs_types::CheckedName;
use fs_workflow::{StepKindWord, WorkflowName};

use super::exec::block_on;
use super::fake::{FakeLink, NoSource, call, id, targets};
use crate::{Importer, Plan, RunOutcome, Runner, Task, TaskRegistry, TaskStep};

fn plan(steps: Vec<TaskStep>) -> Plan {
    Plan::new(WorkflowName::parse("kit-run").expect("a name"), steps)
}

/// Row `task.key-is-standard`: the key of a [`Task`] is a task key of `fs-workflow` (`StepKindWord::shipped`), nothing else.
///
/// # Panics
/// When the row fails.
pub fn task_key_is_standard(task: &dyn Task) {
    assert!(
        StepKindWord::parse(task.key()).is_ok(),
        "row task.key-is-standard: `{}` is not a task key",
        task.key()
    );
}

/// Row `registry.every-standard-key-has-object`: `call`, `do` and `switch` have an object under their own key.
///
/// # Panics
/// When the row fails.
pub fn every_standard_key_has_object(registry: &TaskRegistry) {
    for key in ["call", "do", "switch"] {
        let word = StepKindWord::parse(key).expect("a task key");
        let task = registry.get(&word).unwrap_or_else(|| {
            panic!("row registry.every-standard-key-has-object: no object for {key}")
        });
        assert_eq!(
            task.key(),
            key,
            "row registry.every-standard-key-has-object: wrong key"
        );
    }
}

/// Row `registry.fails-closed`: a key without an object, a call to an unknown namespace and a step that names a missing step all
/// fail `check`, and a run of such a plan sends nothing.
///
/// # Panics
/// When the row fails.
pub fn registry_fails_closed(registry: &TaskRegistry) {
    let targets = targets();
    let mut plans = vec![
        plan(vec![TaskStep::call(
            id("a"),
            call("x:1.0.0@zz-unknown"),
            vec![],
        )]),
        plan(vec![TaskStep::sequence(id("a"), vec![id("ghost")])]),
    ];
    if let Some(word) = StepKindWord::shipped()
        .into_iter()
        .find(|w| registry.get(w).is_none())
    {
        let mut step = TaskStep::sequence(id("a"), vec![]);
        step.key = word;
        plans.push(plan(vec![step]));
    }
    for plan in &plans {
        assert!(
            registry.check(plan, &targets).is_err(),
            "row registry.fails-closed: check accepted a plan that cannot run"
        );
        let link = FakeLink::default();
        let report = block_on(
            Runner::new(
                registry,
                &targets,
                &link,
                &NoSource,
                Budget::of([(STEPS, 10)]),
            )
            .run_plan(plan),
        );
        assert!(
            matches!(report.outcome, RunOutcome::Refused { .. }),
            "row registry.fails-closed: the run was not refused"
        );
        assert!(
            link.sent.borrow().is_empty() && report.trace.is_empty(),
            "row registry.fails-closed: a step ran"
        );
    }
}

/// Row `run.holds-no-rights`: everything a run sends goes through the link it was given (the one way out), and when the door
/// refuses, the run ends refused and does not go on.
///
/// # Panics
/// When the row fails.
pub fn run_holds_no_rights(registry: &TaskRegistry) {
    let targets = targets();
    let plan = plan(vec![
        TaskStep::call(id("a"), call("object.create:1.0.0@fs"), vec![]),
        TaskStep::call(id("b"), call("object.update:1.0.0@fs"), vec![]),
    ]);
    let link = FakeLink::default();
    let run = |link: &FakeLink| {
        block_on(
            Runner::new(
                registry,
                &targets,
                link,
                &NoSource,
                Budget::of([(STEPS, 10)]),
            )
            .run_plan(&plan),
        )
    };
    let report = run(&link);
    assert_eq!(
        *link.sent.borrow(),
        ["object.create", "object.update"],
        "row run.holds-no-rights: not every send went through the link"
    );
    assert_eq!(
        report.applied.len(),
        2,
        "row run.holds-no-rights: applied units are not the link's answers"
    );
    let refusing = FakeLink::default();
    refusing.refuse_from.set(1);
    let report = run(&refusing);
    assert!(
        matches!(report.outcome, RunOutcome::Refused { .. }),
        "row run.holds-no-rights: a refusal of the door did not stop the run"
    );
    assert_eq!(
        refusing.sent.borrow().len(),
        1,
        "row run.holds-no-rights: the run went on after the door refused"
    );
}

/// Row `import.keeps-own-layer`: a refresh replaces the shipped parent and never touches an own layer; empty own layer = shipped.
///
/// # Panics
/// Always until slice S3 (the importer).
pub fn import_keeps_own_layer(importer: &dyn Importer) {
    let _ = importer;
    todo!("WR-S3 kit: shipped refresh keeps the own layer; same file = same step ids")
}
