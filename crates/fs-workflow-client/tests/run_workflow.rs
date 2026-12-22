//! The port a component runs a workflow through: rows against the fake runner.

use fs_kernel_types::{CheckedName, CommandWord, ObjectId};
use fs_workflow_client::{
    FakeDoor, FakeRunner, FieldValue, Refused, RunInput, RunLink, RunReport, RunStarter,
    RunWorkflow, Scripted, Seat, StartRequest, WorkflowName, kit, kit_run,
};

fn runner_for(seat: Seat) -> FakeRunner {
    FakeRunner::new(
        FakeDoor::new(kit::permit(&["records.read", "run.start"], 10), 3),
        seat,
    )
}

fn runner() -> FakeRunner {
    runner_for(Seat::Person)
}

fn word(text: &str) -> CommandWord {
    CommandWord::parse(text).expect("a word")
}

fn ask(name: &str) -> StartRequest {
    StartRequest::new(
        WorkflowName::parse(name).expect("a name"),
        kit::permit(&["records.read"], 5),
    )
}

#[test]
fn a_seat_the_door_refuses_gets_forbidden() {
    kit_run::a_seat_the_door_refuses_gets_forbidden(runner_for);
}

#[test]
fn a_person_is_not_refused_by_the_door() {
    kit_run::a_person_is_not_refused_by_the_door(runner_for);
}

#[test]
fn may_run_agrees_with_the_run() {
    kit_run::may_run_agrees_with_the_run(runner_for);
}

#[test]
fn a_forged_handle_is_refused_as_unknown_run() {
    kit_run::a_forged_handle_is_refused_as_unknown_run(runner_for);
}

#[test]
fn the_depth_limit_keeps_its_own_code() {
    let r = FakeRunner::new(
        FakeDoor::new(kit::permit(&["run.start"], 10), 1),
        Seat::Person,
    );
    let listing = StartRequest::new(
        WorkflowName::parse("game.move.shown").expect("a name"),
        kit::permit(&["run.start"], 5),
    );
    let first = r.start(&Seat::Person, &listing).expect("a first run");
    let report = r.run(&listing, &RunInput::none(), Some(first.handle()));
    assert_eq!(
        report,
        RunReport::Refused {
            code: word("too-deep"),
            params: Vec::new()
        }
    );
}

#[test]
fn a_run_inside_a_run_without_the_start_command_keeps_its_own_code() {
    let r = runner();
    let silent = r
        .start(
            &Seat::Person,
            &StartRequest::new(
                WorkflowName::parse("game.move.shown").expect("a name"),
                kit::permit(&["records.read"], 5),
            ),
        )
        .expect("a first run");
    let report = r.run(
        &ask("game.move.shown"),
        &RunInput::none(),
        Some(silent.handle()),
    );
    assert_eq!(
        report,
        RunReport::Refused {
            code: word("run-start-not-listed"),
            params: Vec::new()
        }
    );
}

#[test]
fn a_refused_seat_starts_nothing_and_may_start_makes_no_run() {
    let r = runner();
    for seat in [Seat::Ai, Seat::Bot, Seat::Module] {
        let _ = runner_for(seat).run(&ask("game.move.shown"), &RunInput::none(), None);
    }
    let _ = r.may_run(&ask("game.move.shown"), None);
    assert_eq!(r.runs_started(), 0, "a refusal or a question made a run");
    let _ = r.run(&ask("game.move.shown"), &RunInput::none(), None);
    assert_eq!(r.runs_started(), 1);
}

#[test]
fn a_refusal_keeps_its_code_and_params_unchanged() {
    let r = runner();
    let params = vec![
        (word("expect"), "7".to_owned()),
        (word("now"), "9".to_owned()),
    ];
    r.script(
        WorkflowName::parse("game.move.shown").expect("a name"),
        Scripted::Refuses(word("match-changed"), params.clone()),
    );
    assert_eq!(
        r.run(&ask("game.move.shown"), &RunInput::none(), None),
        RunReport::Refused {
            code: word("match-changed"),
            params
        }
    );
}

#[test]
fn choice_needed_is_a_refusal_with_the_options_as_params() {
    let r = runner();
    let options = vec![
        (word("option"), "queen".to_owned()),
        (word("option"), "knight".to_owned()),
    ];
    r.script(
        WorkflowName::parse("game.move.shown").expect("a name"),
        Scripted::Refuses(word("choice-needed"), options.clone()),
    );
    let RunReport::Refused { code, params } =
        r.run(&ask("game.move.shown"), &RunInput::none(), None)
    else {
        panic!("choice-needed is a refusal");
    };
    assert_eq!(code, word("choice-needed"));
    assert_eq!(params, options);
}

#[test]
fn a_waiting_run_names_the_step_a_person_must_confirm() {
    let r = runner();
    r.script(
        WorkflowName::parse("object.delete.confirmed").expect("a name"),
        Scripted::Waits(word("confirm")),
    );
    assert_eq!(
        r.run(&ask("object.delete.confirmed"), &RunInput::none(), None),
        RunReport::Waiting {
            step: word("confirm")
        }
    );
}

#[test]
fn the_input_arrives_as_given_objects_by_reference() {
    let r = runner();
    let piece = ObjectId([7; 16]);
    let input = RunInput::none()
        .with_ref(word("piece"), piece)
        .with_field(word("to"), FieldValue::Text("c4".to_owned()))
        .with_field(word("expect"), FieldValue::Whole(7));
    let _ = r.run(&ask("game.move.shown"), &input, None);
    assert_eq!(r.last_input(), Some(input));
}

/// A starter that does not answer `may_start` refuses it: fail closed, never "yes" by default.
#[test]
fn a_starter_that_does_not_answer_may_start_is_refused() {
    struct Silent;
    impl RunStarter for Silent {
        fn start(&self, _: &Seat, _: &StartRequest) -> Result<RunLink, Refused> {
            Err(Refused::TooDeep)
        }
    }
    assert!(matches!(
        Silent.may_start(&Seat::Person, &ask("game.move.shown")),
        Err(Refused::Forbidden(_))
    ));
}
