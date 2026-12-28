//! Rows of the plan reader: a workflow object as rows becomes the plan of the smallest runner, or is refused by name.

use fs_core_command::{ParamName, WorkflowName};
use fs_core_value::{CheckedName as _, CommandWord, ModuleName, ProgramName};
use fs_workflow_runner::{
    ArgSource, ArgumentRow, FlowRow, PlanRows, ReadRefused, SourceRow, StepRow, plan_from_rows,
};

fn step(id: &str, flow: FlowRow) -> StepRow {
    StepRow {
        id: id.to_owned(),
        task: "call".to_owned(),
        module: Some(ModuleName::parse("notes").unwrap()),
        word: Some(CommandWord::parse("create").unwrap()),
        flow,
        operator: None,
        seat: None,
    }
}

fn ctx(text: &str) -> SourceRow {
    SourceRow::Context(fs_core_value::ContextRef::parse(text).unwrap())
}

fn argument(step: &str, name: &str, source: SourceRow) -> ArgumentRow {
    ArgumentRow {
        step: step.to_owned(),
        name: ParamName::parse(name).unwrap(),
        source,
    }
}

fn rows() -> PlanRows {
    PlanRows {
        name: WorkflowName::parse("object.create").unwrap(),
        program: None,
        kind: None,
        word: None,
        variant: None,
        steps: vec![step("make", FlowRow::End)],
        arguments: vec![
            argument("make", "title", ctx(".input.title")),
            argument("make", "kind", SourceRow::Literal("note".to_owned())),
        ],
        cases: Vec::new(),
        tests: Vec::new(),
        members: 0,
        unread: Vec::new(),
    }
}

#[test]
fn a_one_step_call_flow_reads_with_its_arguments_in_order() {
    let plan = plan_from_rows(&rows()).unwrap();
    assert_eq!(plan.steps().len(), 1);
    let call = &plan.steps()[0];
    assert_eq!(call.word.to_string(), "create");
    assert_eq!(call.args[0].0.as_str(), "title");
    assert_eq!(
        call.args[0].1,
        ArgSource::Input(ParamName::parse("title").unwrap())
    );
    assert_eq!(call.args[1].1, ArgSource::Literal("note".to_owned()));
    assert_eq!(plan.program(), None);
}

#[test]
fn the_subject_and_a_bound_program_are_kept() {
    let mut bound = rows();
    bound.program = Some(ProgramName::parse("notes").unwrap());
    bound.arguments = vec![argument("make", "record", ctx(".subject"))];
    let plan = plan_from_rows(&bound).unwrap();
    assert_eq!(plan.steps()[0].args[0].1, ArgSource::Subject);
    assert_eq!(plan.program().unwrap().as_str(), "notes");
}

#[test]
fn two_steps_run_in_the_order_of_the_rows() {
    let mut two = rows();
    two.steps = vec![
        step("first", FlowRow::Continue),
        step("second", FlowRow::End),
    ];
    two.arguments = vec![argument("second", "x", SourceRow::Literal("1".to_owned()))];
    let plan = plan_from_rows(&two).unwrap();
    assert_eq!(plan.steps().len(), 2);
    assert_eq!(plan.steps()[0].args.len(), 0);
    assert_eq!(plan.steps()[1].args.len(), 1);
}

#[test]
fn the_digest_is_stable_and_follows_every_part() {
    let base = plan_from_rows(&rows()).unwrap();
    assert_eq!(base.digest(), plan_from_rows(&rows()).unwrap().digest());
    let mut other_value = rows();
    other_value.arguments[1].source = SourceRow::Literal("task".to_owned());
    let mut other_program = rows();
    other_program.program = Some(ProgramName::parse("notes").unwrap());
    let mut other_name = rows();
    other_name.name = WorkflowName::parse("object.update").unwrap();
    for changed in [other_value, other_program, other_name] {
        assert_ne!(base.digest(), plan_from_rows(&changed).unwrap().digest());
    }
}

#[test]
fn what_this_runner_does_not_run_is_refused_by_name() {
    let mut unread = rows();
    unread.unread = vec![("make".to_owned(), "with".to_owned())];
    assert!(matches!(
        plan_from_rows(&unread),
        Err(ReadRefused::Unread { .. })
    ));

    let mut task = rows();
    task.steps[0].task = "switch".to_owned();
    assert!(matches!(
        plan_from_rows(&task),
        Err(ReadRefused::NotRunnable { .. })
    ));

    let mut jump = rows();
    jump.steps[0].flow = FlowRow::Goto("make".to_owned());
    assert!(matches!(
        plan_from_rows(&jump),
        Err(ReadRefused::Flow { .. })
    ));

    let mut early_end = rows();
    early_end.steps = vec![step("first", FlowRow::End), step("second", FlowRow::End)];
    assert!(matches!(
        plan_from_rows(&early_end),
        Err(ReadRefused::Flow { .. })
    ));

    let mut branches = rows();
    branches.members = 1;
    assert!(matches!(
        plan_from_rows(&branches),
        Err(ReadRefused::Flow { .. })
    ));

    let mut reads_answer = rows();
    reads_answer.arguments[0].source = ctx(".step.earlier.id");
    assert!(matches!(
        plan_from_rows(&reads_answer),
        Err(ReadRefused::ForwardReference { .. })
    ));
}

#[test]
fn malformed_rows_are_refused() {
    let mut twice = rows();
    twice.steps = vec![step("make", FlowRow::Continue), step("make", FlowRow::End)];
    assert_eq!(
        plan_from_rows(&twice),
        Err(ReadRefused::DuplicateStep("make".to_owned()))
    );

    let mut no_target = rows();
    no_target.steps[0].word = None;
    assert!(matches!(
        plan_from_rows(&no_target),
        Err(ReadRefused::NoTarget(_))
    ));

    let mut stray = rows();
    stray
        .arguments
        .push(argument("ghost", "x", ctx(".subject")));
    assert_eq!(
        plan_from_rows(&stray),
        Err(ReadRefused::BadArgument("ghost".to_owned()))
    );

    let mut name_twice = rows();
    name_twice
        .arguments
        .push(argument("make", "title", ctx(".subject")));
    assert_eq!(
        plan_from_rows(&name_twice),
        Err(ReadRefused::BadArgument("make".to_owned()))
    );

    let mut empty = rows();
    empty.steps.clear();
    empty.arguments.clear();
    assert!(matches!(plan_from_rows(&empty), Err(ReadRefused::Plan(_))));
}

#[test]
fn a_reference_to_an_earlier_step_reads_and_to_the_same_later_or_unknown_step_does_not() {
    let mut two = rows();
    two.steps = vec![
        step("first", FlowRow::Continue),
        step("second", FlowRow::End),
    ];
    two.arguments = vec![argument("second", "x", ctx(".step.first.id"))];
    let plan = plan_from_rows(&two).unwrap();
    assert_eq!(
        plan.steps()[1].args[0].1,
        ArgSource::Step {
            earlier: 0,
            field: fs_core_value::FieldPath::parse("id").unwrap()
        }
    );
    for (reader, text) in [
        ("first", ".step.first.id"),
        ("first", ".step.second.id"),
        ("second", ".step.second.id"),
        ("second", ".step.nowhere.id"),
    ] {
        let mut bad = two.clone();
        bad.arguments = vec![argument(reader, "x", ctx(text))];
        assert_eq!(
            plan_from_rows(&bad).err(),
            Some(ReadRefused::ForwardReference {
                step: reader.to_owned()
            }),
            "{reader} reads {text}"
        );
    }
}

#[test]
fn a_step_whose_task_module_or_word_is_written_as_a_reference_does_not_read() {
    // The module and the word are typed names: a reference text is not one, so no row can carry it.
    assert!(ModuleName::parse(".input.x").is_err());
    assert!(CommandWord::parse(".input.x").is_err());
    assert!(CommandWord::parse(".subject").is_err());
    // The task key is text: a reference there is a task the runner does not run.
    let mut by_task = rows();
    by_task.steps[0].task = ".input.x".to_owned();
    assert!(matches!(
        plan_from_rows(&by_task),
        Err(ReadRefused::NotRunnable { .. })
    ));
}

#[test]
fn the_operator_and_the_seat_of_a_step_are_in_the_digest() {
    let base = plan_from_rows(&rows()).unwrap();
    let mut with_operator = rows();
    with_operator.steps[0].operator = Some("approve".to_owned());
    let operator = plan_from_rows(&with_operator).unwrap();
    assert_ne!(base.digest(), operator.digest());
    let mut with_seat = with_operator.clone();
    with_seat.steps[0].seat = Some(fs_workflow_runner::seat_from_column("machine:a").unwrap());
    let seat = plan_from_rows(&with_seat).unwrap();
    assert_ne!(operator.digest(), seat.digest());
    let mut other_seat = with_seat.clone();
    other_seat.steps[0].seat = Some(fs_workflow_runner::seat_from_column("machine:b").unwrap());
    assert_ne!(
        seat.digest(),
        plan_from_rows(&other_seat).unwrap().digest(),
        "a seat changed after the run began never matches the pinned digest"
    );
    assert_eq!(
        seat.digest(),
        plan_from_rows(&with_seat).unwrap().digest(),
        "the same rows give the same digest"
    );
}

#[test]
fn an_absent_operator_and_an_empty_one_are_not_the_same_bytes() {
    let absent = plan_from_rows(&rows()).unwrap();
    let mut empty = rows();
    empty.steps[0].operator = Some(String::new());
    assert_ne!(absent.digest(), plan_from_rows(&empty).unwrap().digest());
}
