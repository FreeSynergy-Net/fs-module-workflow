//! The port a component runs a workflow through: rows against the fake runner.

use fs_kernel_types::{CheckedName, CommandWord, ObjectId};
use fs_workflow_client::{
    FakeDoor, FakeRunner, FieldValue, Refused, RunInput, RunLink, RunReport, RunStarter,
    RunWorkflow, Scripted, Seat, StartRequest, WorkflowName, kit, kit_run,
};

fn runner() -> FakeRunner {
    FakeRunner::new(FakeDoor::new(
        kit::permit(&["records.read", "run.start"], 10),
        3,
    ))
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
    kit_run::a_seat_the_door_refuses_gets_forbidden(&runner());
}

#[test]
fn a_person_is_not_refused_by_the_door() {
    kit_run::a_person_is_not_refused_by_the_door(&runner());
}

#[test]
fn may_start_agrees_with_the_run() {
    kit_run::may_start_agrees_with_the_run(&runner());
}

#[test]
fn a_refused_seat_starts_nothing_and_may_start_makes_no_run() {
    let r = runner();
    for seat in [Seat::Ai, Seat::Bot, Seat::Module] {
        let _ = r.run(&seat, &ask("game.move.shown"), &RunInput::none());
    }
    let _ = r.may_start(&Seat::Person, &ask("game.move.shown"));
    assert_eq!(r.runs_started(), 0, "a refusal or a question made a run");
    let _ = r.run(&Seat::Person, &ask("game.move.shown"), &RunInput::none());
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
        r.run(&Seat::Person, &ask("game.move.shown"), &RunInput::none()),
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
        r.run(&Seat::Person, &ask("game.move.shown"), &RunInput::none())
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
        r.run(
            &Seat::Person,
            &ask("object.delete.confirmed"),
            &RunInput::none()
        ),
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
    let _ = r.run(&Seat::Person, &ask("game.move.shown"), &input);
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
