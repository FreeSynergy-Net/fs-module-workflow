//! The port a component runs a workflow through: the kit rows and the scripted rows against the fake runner.

use std::future::Future;

use fs_kernel_interfaces::module::{RecordId, TargetType};
use fs_kernel_types::{CheckedName, CommandWord, ObjectId};
use fs_workflow_client::{
    FakeRunner, FieldValue, Refused, RunInput, RunLink, RunReport, RunStarter, RunTarget,
    RunWorkflow, Scripted, Seat, StartRequest, WorkflowName, kit, kit_run,
};

fn runner_for(seat: Seat) -> FakeRunner {
    FakeRunner::new(
        kit::door(kit::permit(&["records.read", "run.start"], 10), 3),
        seat,
    )
}

fn runner() -> FakeRunner {
    runner_for(Seat::Person)
}

fn word(text: &str) -> CommandWord {
    CommandWord::parse(text).expect("a word")
}

fn name(text: &str) -> WorkflowName {
    WorkflowName::parse(text).expect("a name")
}

fn ask(text: &str) -> StartRequest {
    StartRequest::new(name(text))
}

fn wait<T>(future: impl Future<Output = T>) -> T {
    futures_executor::block_on(future)
}

fn refused(code: &str) -> RunReport {
    RunReport::Refused {
        code: word(code),
        params: Vec::new(),
    }
}

#[test]
fn a_seat_the_door_refuses_gets_forbidden() {
    wait(kit_run::a_seat_the_door_refuses_gets_forbidden(runner_for));
}

#[test]
fn a_person_is_not_refused_by_the_door() {
    wait(kit_run::a_person_is_not_refused_by_the_door(runner_for));
}

#[test]
fn may_run_agrees_with_the_run() {
    wait(kit_run::may_run_agrees_with_the_run(runner_for));
}

#[test]
fn a_forged_handle_is_refused_as_unknown_run() {
    wait(kit_run::a_forged_handle_is_refused_as_unknown_run(
        runner_for,
    ));
}

#[test]
fn the_depth_limit_keeps_its_own_code() {
    let r = FakeRunner::new(kit::door(kit::permit(&["run.start"], 10), 1), Seat::Person);
    let first = r
        .start(&Seat::Person, &ask("kit.chain"))
        .expect("a first run");
    let report = wait(r.run(&ask("kit.chain"), &RunInput::none(), Some(first.handle())));
    assert_eq!(report, refused("too-deep"));
}

#[test]
fn a_run_inside_a_run_without_the_start_command_keeps_its_own_code() {
    let r = runner();
    let silent = r
        .start(&Seat::Person, &ask("kit.silent"))
        .expect("a first run");
    let report = wait(r.run(&ask("kit.silent"), &RunInput::none(), Some(silent.handle())));
    assert_eq!(report, refused("run-start-not-listed"));
}

#[test]
fn a_workflow_naming_an_unknown_profile_is_refused_not_defaulted() {
    use fs_workflow_client::FakeDoor;
    let door = FakeDoor::new(kit::permit(&["records.read"], 5), 3)
        .with_workflow(name("kit.ghost"), word("no-such-profile"));
    let r = FakeRunner::new(door, Seat::Person);
    assert_eq!(
        wait(r.run(&ask("kit.ghost"), &RunInput::none(), None)),
        refused("forbidden")
    );
}

#[test]
fn a_refused_seat_starts_nothing_and_may_run_makes_no_run() {
    let r = runner();
    for seat in [Seat::Ai, Seat::Bot, Seat::Module] {
        let _ = wait(runner_for(seat).run(&ask("game.move.shown"), &RunInput::none(), None));
    }
    let _ = wait(r.may_run(&ask("game.move.shown"), None));
    assert_eq!(r.runs_started(), 0, "a refusal or a question made a run");
    let _ = wait(r.run(&ask("game.move.shown"), &RunInput::none(), None));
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
        name("game.move.shown"),
        Scripted::Refuses(word("match-changed"), params.clone()),
    );
    assert_eq!(
        wait(r.run(&ask("game.move.shown"), &RunInput::none(), None)),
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
        name("game.move.shown"),
        Scripted::Refuses(word("choice-needed"), options.clone()),
    );
    let RunReport::Refused { code, params } =
        wait(r.run(&ask("game.move.shown"), &RunInput::none(), None))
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
        name("object.delete.confirmed"),
        Scripted::Waits(word("confirm")),
    );
    assert_eq!(
        wait(r.run(&ask("object.delete.confirmed"), &RunInput::none(), None)),
        RunReport::Waiting {
            step: word("confirm")
        }
    );
}

#[test]
fn the_input_arrives_as_given_objects_by_reference() {
    let r = runner();
    let input = RunInput::none()
        .with_ref(word("piece"), ObjectId([7; 16]))
        .with_field(word("to"), FieldValue::Text("c4".to_owned()))
        .with_field(word("expect"), FieldValue::Whole(7));
    let _ = wait(r.run(&ask("game.move.shown"), &input, None));
    assert_eq!(r.last_input(), Some(input));
}

/// The record an action is about arrives as a typed target (type + record id), never as two texts: the input keeps both words, empty
/// words are no target at all (`parse` refuses them), and an input with no target says so.
#[test]
fn the_target_of_an_action_arrives_typed() {
    let r = runner();
    let target = RunTarget::new(
        TargetType::parse("Task").expect("a type"),
        RecordId::parse("task-42").expect("a record"),
    );
    let input = RunInput::none().about(target.clone());
    let _ = wait(r.run(&ask("object.delete.confirmed"), &input, None));
    let got = r.last_input().expect("an input");
    assert_eq!(got.target(), Some(&target));
    assert_eq!(got.target().map(|t| t.kind().as_str()), Some("Task"));
    assert_eq!(
        got.target().and_then(|t| t.record()).map(RecordId::as_str),
        Some("task-42")
    );
    assert!(RunInput::none().target().is_none());
    assert!(TargetType::parse("").is_none() && RecordId::parse("").is_none());
}

/// A start on a WHOLE kind (no record yet, `object.create`) keeps the kind and says it has no record.
#[test]
fn a_kind_only_target_has_no_record() {
    let r = runner();
    let target = RunTarget::of_kind(TargetType::parse("Task").expect("a type"));
    let _ = wait(r.run(
        &ask("object.create.direct"),
        &RunInput::none().about(target.clone()),
        None,
    ));
    let got = r.last_input().expect("an input");
    assert_eq!(got.target(), Some(&target));
    assert_eq!(got.target().map(|t| t.kind().as_str()), Some("Task"));
    assert!(got.target().is_some_and(|t| t.record().is_none()));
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

/// The same for the component port: a runner that does not answer `may_run` refuses it.
#[test]
fn a_runner_that_does_not_answer_may_run_is_refused() {
    struct Silent;
    impl RunWorkflow for Silent {
        #[allow(clippy::unused_async_trait_impl)]
        async fn run(
            &self,
            _: &StartRequest,
            _: &RunInput,
            _: Option<&fs_workflow_client::RunHandle>,
        ) -> RunReport {
            refused("forbidden")
        }
    }
    assert!(matches!(
        wait(Silent.may_run(&ask("game.move.shown"), None)),
        Err(Refused::Forbidden(_))
    ));
}

/// The rule: `may_run` is for persons. The fake refuses the seat of a known run by itself, as the real door does; a handle the door
/// does not know is still refused as `unknown-run`.
#[test]
fn may_run_is_for_persons_and_a_run_seat_is_refused_by_itself() {
    let runner = runner();
    let link = runner
        .start(&Seat::Person, &ask("object.update.direct"))
        .expect("a run");
    assert_eq!(
        wait(runner.may_run(&ask("object.update.direct"), Some(link.handle()))),
        Err(Refused::Forbidden("may-run-is-for-persons"))
    );
    let forged = fs_workflow_client::HandleBook::new().issue(kit::permit(&["run.start"], 9), 0);
    assert_eq!(
        wait(runner.may_run(&ask("object.update.direct"), Some(forged.handle()))),
        Err(Refused::Forbidden("unknown-run"))
    );
    assert_eq!(
        wait(runner.may_run(&ask("object.update.direct"), None)),
        Ok(())
    );
}

/// The door's own book answers first: a forged handle plus a workflow whose profile the door does not know is `unknown-run`, as at the real
/// door (never `unknown-profile`, never the run-seat refusal).
#[test]
fn a_forged_handle_is_unknown_run_even_when_the_workflow_names_an_unknown_profile() {
    let door = kit::door(kit::permit(&["records.read", "run.start"], 10), 3)
        .with_workflow(name("w.flow"), word("nope"));
    let runner = FakeRunner::new(door, Seat::Person);
    let forged = fs_workflow_client::HandleBook::new().issue(kit::permit(&["run.start"], 9), 0);
    assert_eq!(
        wait(runner.may_run(&ask("w.flow"), Some(forged.handle()))),
        Err(Refused::Forbidden("unknown-run"))
    );
}
