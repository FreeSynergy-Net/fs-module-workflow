//! What a step may read of the run, and what a run shows of what it read: only a step that has run on EVERY path can be read, and a
//! value that must not be kept (a secret) is shown nowhere.
//!
//! Pattern: Scenario rows over `plan_from_rows` and the fakes of `tests/support`. This runner is a plain sequence: a flow that could skip
//! a step is refused as a whole before the first step (`plan-flow`), so a step that may not have run is never a source; the rest of the
//! old row (a step on every path of a `switch`) comes with the flow cut.

mod support;

use fs_core_command::{ParamName, WorkflowName};
use fs_core_value::{BasicType, CheckedName as _, CommandWord, ContextRef, ModuleName};
use fs_workflow_runner::{
    ArgumentRow, CaseRow, FlowRow, OutcomeKind, PlanRows, ReadRefused, RunState, SourceRow,
    StepOutcome, StepRow, TestKind, TestRow, plan_from_rows,
};
use support::*;

fn call_row(id: &str, flow: FlowRow) -> StepRow {
    StepRow {
        id: id.to_owned(),
        task: "call".to_owned(),
        module: Some(ModuleName::parse("notes").expect("a module")),
        word: Some(CommandWord::parse("create").expect("a word")),
        flow,
        operator: None,
        seat: None,
    }
}

fn reads(step: &str, from: &str) -> ArgumentRow {
    ArgumentRow {
        step: step.to_owned(),
        name: ParamName::parse("target").expect("a name"),
        source: SourceRow::Context(
            ContextRef::parse(&format!(".step.{from}.id")).expect("a reference"),
        ),
    }
}

fn rows(steps: Vec<StepRow>, arguments: Vec<ArgumentRow>) -> PlanRows {
    PlanRows {
        name: WorkflowName::parse("object.create").expect("a name"),
        program: None,
        kind: None,
        word: None,
        variant: None,
        steps,
        arguments,
        cases: Vec::new(),
        tests: Vec::new(),
        members: 0,
        unread: Vec::new(),
    }
}

/// `one`, a `gate` that can jump past `mid` to `last`, `mid`, and `last`, which reads `read`.
fn skipping(read: &str) -> PlanRows {
    let mut gate = call_row("gate", FlowRow::Continue);
    "switch".clone_into(&mut gate.task);
    let mut flow = rows(
        vec![
            call_row("one", FlowRow::Continue),
            gate,
            call_row("mid", FlowRow::Continue),
            call_row("last", FlowRow::End),
        ],
        vec![reads("last", read)],
    );
    flow.cases = vec![CaseRow {
        step: "gate".to_owned(),
        key: "yes".to_owned(),
        flow: FlowRow::Goto("last".to_owned()),
    }];
    flow.tests = vec![TestRow {
        case_key: "yes".to_owned(),
        of: "one".to_owned(),
        kind: TestKind::Answer(OutcomeKind::Yes),
    }];
    flow
}

#[test]
fn only_a_step_on_every_path_can_be_read() {
    // A flow that can skip `mid` is no plan of this runner, whichever step the last one reads: refused as a whole, by name.
    for read in ["mid", "one"] {
        assert!(
            matches!(
                plan_from_rows(&skipping(read)),
                Err(ReadRefused::Flow { .. })
            ),
            "{read}"
        );
    }
    // In a plain sequence every earlier step is on every path: it reads.
    let line = |read: &str| {
        rows(
            vec![
                call_row("one", FlowRow::Continue),
                call_row("mid", FlowRow::Continue),
                call_row("last", FlowRow::End),
            ],
            vec![reads("last", read)],
        )
    };
    for read in ["one", "mid"] {
        assert!(plan_from_rows(&line(read)).is_ok(), "{read}");
    }
    // A step that comes later, the step itself, or one the workflow does not have is no source.
    for read in ["last", "nothing"] {
        assert!(
            matches!(
                plan_from_rows(&line(read)),
                Err(ReadRefused::ForwardReference { .. })
            ),
            "{read}"
        );
    }
}

#[test]
fn a_result_never_shows_its_values() {
    let secret = Shared {
        outputs: &[("create", BasicType::Secret)],
        ..Shared::default()
    };
    let r = runner(Line::with(secret), Log::default(), BOTH);
    let p = plan(vec![
        step("create", vec![]),
        step("link", vec![("target", step_value(0))]),
    ]);
    let report = r
        .run(
            &Call("person:a"),
            &p,
            &start(&[("title", "hidden-title")], false),
        )
        .expect("the run exists");
    assert_eq!(report.state, RunState::Refused);
    let steps = r.log().steps.borrow();
    assert_eq!(steps[0].0.outcome, StepOutcome::SecretWithheld);
    // Whatever the run left behind and however it is shown, the secret text of the answer is nowhere, and neither is an input.
    let shown = format!("{:?} {:?} {report:?}", steps, r.log().began.borrow());
    for text in ["value-text", "hidden-title"] {
        assert!(!shown.contains(text), "`{text}` is shown in {shown}");
    }
    assert!(
        shown.contains("secret-in-reference"),
        "the refusal is named, never the value: {shown}"
    );
}

fn step_value(earlier: usize) -> fs_workflow_runner::ArgSource {
    fs_workflow_runner::ArgSource::Step {
        earlier,
        field: fs_core_value::FieldPath::parse("value").expect("a field"),
    }
}
