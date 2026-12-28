//! The flat part tables of a workflow object become typed rows in one place; a column that does not read is a refusal with a code.

use fs_workflow_runner::{FlowRow, OutcomeKind, SourceRow, TestKind, plan_from_rows};
use fs_workflow_starter::{PartRow, PartTables, rows_from_parts};

fn row(pairs: &[(&str, &str)]) -> PartRow {
    pairs
        .iter()
        .map(|(column, text)| ((*column).to_owned(), (*text).to_owned()))
        .collect()
}

/// The `new-task` workflow of the Tasks program (the creation rows of the demo draft): one call step, the title from the input.
fn new_task() -> PartTables {
    PartTables {
        name: "new-task".to_owned(),
        program: Some("tasks".to_owned()),
        kind: None,
        word: None,
        variant: None,
        step: vec![row(&[
            ("step-id", "create"),
            ("task", "call"),
            ("module", "tasks"),
            ("word", "create"),
            ("flow", "end"),
        ])],
        argument: vec![
            row(&[
                ("step-id", "create"),
                ("name", "title"),
                ("kind", "ref"),
                ("ref", ".input.title"),
            ]),
            row(&[
                ("step-id", "create"),
                ("name", "done"),
                ("kind", "literal"),
                ("literal", "0"),
            ]),
        ],
        ..PartTables::default()
    }
}

#[test]
fn the_tables_of_new_task_read_and_the_plan_runs_in_the_runner_reader() {
    let rows = rows_from_parts(&new_task()).expect("typed rows");
    assert_eq!(rows.steps.len(), 1);
    assert_eq!(rows.steps[0].flow, FlowRow::End);
    assert!(matches!(rows.arguments[0].source, SourceRow::Context(_)));
    assert!(matches!(&rows.arguments[1].source, SourceRow::Literal(text) if text == "0"));
    let plan = plan_from_rows(&rows).expect("a plan");
    assert_eq!(plan.steps().len(), 1);
    assert_eq!(
        plan.program().map(ToString::to_string).as_deref(),
        Some("tasks")
    );
}

#[test]
fn a_missing_or_unreadable_column_is_a_refusal_with_a_code_never_a_default() {
    for (mutate, code) in [
        (
            (|t: &mut PartTables| t.step[0].retain(|(c, _)| c != "task")) as fn(&mut PartTables),
            "parts-column-missing",
        ),
        (
            |t| {
                t.step[0].iter_mut().for_each(|(c, v)| {
                    if c == "module" {
                        *v = ".input.x".to_owned();
                    }
                });
            },
            "parts-module-unreadable",
        ),
        (
            |t| {
                t.step[0].iter_mut().for_each(|(c, v)| {
                    if c == "flow" {
                        *v = "sideways".to_owned();
                    }
                });
            },
            "parts-flow-unreadable",
        ),
        (
            |t| {
                t.argument[0].iter_mut().for_each(|(c, v)| {
                    if c == "ref" {
                        *v = "input.title".to_owned();
                    }
                });
            },
            "parts-source-unreadable",
        ),
        (
            |t| {
                t.argument[0].iter_mut().for_each(|(c, v)| {
                    if c == "kind" {
                        *v = "both".to_owned();
                    }
                });
            },
            "parts-kind-unreadable",
        ),
        (
            |t| t.name = "Not A Name".to_owned(),
            "parts-workflow-unreadable",
        ),
    ] {
        let mut tables = new_task();
        mutate(&mut tables);
        assert_eq!(
            rows_from_parts(&tables).err().map(|why| why.0),
            Some(code),
            "{code}"
        );
    }
}

#[test]
fn goto_cases_tests_and_unread_rows_are_typed_and_carried() {
    let mut tables = new_task();
    tables.step[0].retain(|(c, _)| c != "flow");
    tables.step[0].push(("flow".to_owned(), "goto".to_owned()));
    assert_eq!(
        rows_from_parts(&tables).err().map(|why| why.0),
        Some("parts-column-missing")
    );
    tables.step[0].push(("flow-target".to_owned(), "create".to_owned()));
    tables.case = vec![row(&[
        ("step-id", "create"),
        ("case-key", "a"),
        ("flow", "end"),
    ])];
    tables.test = vec![row(&[
        ("case-key", "a"),
        ("kind", "answer"),
        ("of", "create"),
        ("answer-on", "not-yet"),
    ])];
    tables.unread = vec![row(&[("step-id", "create"), ("part", "then")])];
    let rows = rows_from_parts(&tables).expect("typed rows");
    assert_eq!(rows.steps[0].flow, FlowRow::Goto("create".to_owned()));
    assert_eq!(rows.tests[0].kind, TestKind::Answer(OutcomeKind::NotYet));
    assert_eq!(rows.unread, [("create".to_owned(), "then".to_owned())]);
    // `open` is no outcome kind: a sheet that still says it does not read (fail closed) until the word wave.
    tables.test[0].iter_mut().for_each(|(c, v)| {
        if c == "answer-on" {
            *v = "open".to_owned();
        }
    });
    assert_eq!(
        rows_from_parts(&tables).err().map(|why| why.0),
        Some("parts-answer-unreadable")
    );
}
