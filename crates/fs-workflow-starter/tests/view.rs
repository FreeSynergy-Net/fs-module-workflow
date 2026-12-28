//! The runs as the rows of a window: typed, read only, never a sentence and never a secret.

use fs_core_command::{AnswerValue, CommandAnswer, Refusal, RefusalCode, WorkflowName};
use fs_core_value::{
    BasicType, BasicValue as _, CheckedName as _, CommandWord, ModuleName, ObjectId, Reference,
};
use fs_workflow_runner::{PlanDigest, RunHeader, RunState, StepOutcome, StepRecord};
use fs_workflow_starter::{RunData, StepResult, run_rows};

const RUN: &str = "0193a5c0-7d3e-7000-8000-0000000000aa";
const TASK: &str = "0193a5c0-7d3e-7000-8000-0000000000bb";

fn record(position: u32, word: &str, outcome: StepOutcome) -> StepRecord {
    StepRecord {
        position,
        module: ModuleName::parse("tasks").unwrap(),
        word: CommandWord::parse(word).unwrap(),
        outcome,
    }
}

fn run(state: RunState, steps: Vec<StepRecord>) -> RunData {
    RunData {
        run: ObjectId::parse(RUN).unwrap(),
        header: RunHeader {
            workflow: WorkflowName::parse("new-task").unwrap(),
            digest: PlanDigest::of(b"d"),
            initiator: Reference::parse("person:a").unwrap(),
            via: None,
        },
        state,
        steps,
    }
}

#[test]
fn a_run_is_one_row_with_its_steps_in_order() {
    let task = ObjectId::parse(TASK).unwrap();
    let rows = run_rows(&[run(
        RunState::Done,
        vec![record(
            1,
            "create",
            StepOutcome::Answered(CommandAnswer::Object(task)),
        )],
    )]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].workflow, "new-task");
    assert_eq!(rows[0].started_by, "person:a");
    assert_eq!(rows[0].state, RunState::Done);
    assert_eq!(rows[0].run.to_string(), RUN);
    assert_eq!(rows[0].steps[0].word, "create");
    assert_eq!(rows[0].steps[0].result, StepResult::Object(task));
}

#[test]
fn a_failed_run_shows_the_code_of_the_step_that_stopped_it() {
    let refusal = Refusal {
        code: RefusalCode::WordUnknown,
        detail: Some("free text of the module".to_owned()),
    };
    let rows = run_rows(&[run(
        RunState::Refused,
        vec![
            record(
                1,
                "create",
                StepOutcome::Answered(CommandAnswer::Refused(refusal)),
            ),
            record(2, "link", StepOutcome::NotSent("wire-closed")),
        ],
    )]);
    assert_eq!(rows[0].state, RunState::Refused);
    assert_eq!(
        rows[0].steps[0].result,
        StepResult::Refused("word-unknown".to_owned())
    );
    assert_eq!(
        rows[0].steps[1].result,
        StepResult::NotSent("wire-closed".to_owned())
    );
}

#[test]
fn an_output_shows_its_kind_and_never_its_value_and_a_secret_is_withheld() {
    let output = AnswerValue::new(BasicType::Text, "visible-value").unwrap();
    let rows = run_rows(&[run(
        RunState::Done,
        vec![
            record(
                1,
                "ask",
                StepOutcome::Answered(CommandAnswer::Output(output)),
            ),
            record(2, "token", StepOutcome::SecretWithheld),
        ],
    )]);
    assert!(
        matches!(&rows[0].steps[0].result, StepResult::Output(kind) if !kind.contains("visible"))
    );
    assert!(!format!("{rows:?}").contains("visible-value"));
    assert_eq!(rows[0].steps[1].result, StepResult::SecretWithheld);
}

#[test]
fn an_unresolved_reference_names_the_step_and_the_field() {
    let rows = run_rows(&[run(
        RunState::Refused,
        vec![record(
            2,
            "link",
            StepOutcome::Unresolved {
                code: "unresolved-reference",
                from: 1,
                field: "name".to_owned(),
            },
        )],
    )]);
    assert_eq!(
        rows[0].steps[0].result,
        StepResult::Unresolved {
            code: "unresolved-reference".to_owned(),
            from: 1,
            field: "name".to_owned()
        }
    );
}
