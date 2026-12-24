//! The real adapter runs the SAME kit rows as the fake runner (`fs_workflow_client::kit_run`), over a real `Ports`.

mod support;

#[allow(unused_imports)]
use std::fs;
use support::*;

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::Utc;
use fs_workflow_client::{RunInput, RunReport, RunWorkflow, kit_run};
use fs_workflow_door::WordOwners;

#[test]
fn a_seat_the_door_refuses_gets_forbidden() {
    futures_executor::block_on(kit_run::a_seat_the_door_refuses_gets_forbidden(make));
}

#[test]
fn a_person_is_not_refused_by_the_door() {
    futures_executor::block_on(kit_run::a_person_is_not_refused_by_the_door(make));
}

#[test]
fn may_run_agrees_with_the_run() {
    futures_executor::block_on(kit_run::may_run_agrees_with_the_run(make));
}

#[test]
fn a_forged_handle_is_refused_as_unknown_run() {
    futures_executor::block_on(kit_run::a_forged_handle_is_refused_as_unknown_run(make));
}

/// A person's run of a data workflow goes through the door and the runner and ends `done`.
#[test]
fn a_person_runs_a_data_workflow_to_the_end() {
    let c = make(fs_workflow_client::Seat::Person);
    let report =
        futures_executor::block_on(c.run(&ask("object.update.direct"), &RunInput::none(), None));
    assert_eq!(report, done());
}

fn done() -> RunReport {
    RunReport::Done {
        result: None,
        code: fs_kernel_types::CommandWord::parse("done").expect("a word"),
    }
}

/// A workflow that does not exist is `not-found`, never a silent skip and never a run.
#[test]
fn a_missing_workflow_is_not_found() {
    let c = make(fs_workflow_client::Seat::Person);
    let report =
        futures_executor::block_on(c.run(&ask("no.such.workflow"), &RunInput::none(), None));
    assert!(matches!(report, RunReport::Refused { code, .. } if code.as_str() == "not-found"));
}

/// The start rule is the bound word's DATA: the door's answer for a bot differs by the word's own `human_only` fact (the open word
/// goes on to the profile of the seat, the human-only word stops at `human-only`); no seat class is named in this crate.
#[test]
fn the_word_s_own_fact_decides_for_a_bot() {
    let why = |human_only: bool| {
        let c = connection(Actor::Bot, human_only);
        let declared = c
            .owners
            .declaration_of(&KindName::parse("Object").expect("a kind"))
            .expect("an owner");
        let refusal = futures_executor::block_on(c.ports.clears_declared(
            &c.seat,
            declared,
            "object.update",
            Utc::from_millis(0),
        ))
        .expect_err("a bot has no profile here");
        format!("{refusal:?}")
    };
    assert!(why(true).contains("human-only"), "{}", why(true));
    assert!(!why(false).contains("human-only"), "{}", why(false));
}

/// A person is cleared by a word that lists a person, human-only or not; a workflow without a binding is refused.
#[test]
fn a_person_clears_both_kinds_of_word() {
    for human_only in [false, true] {
        let c = connection(Actor::Person, human_only);
        assert_eq!(
            futures_executor::block_on(c.runner().may_run(&ask("object.update.direct"), None)),
            Ok(())
        );
    }
}

/// Interim (M3): a non-person ROOT seat is refused by the runner itself, in `may_run` and in `run`, whatever the word says (open or
/// human-only), until the run's profile is proven a subset of the starter's rights.
#[test]
fn a_bot_root_seat_is_refused_by_the_runner_for_every_word() {
    for human_only in [false, true] {
        let c = connection(Actor::Bot, human_only);
        let request = ask("object.update.direct");
        assert_eq!(
            futures_executor::block_on(c.runner().may_run(&request, None)),
            Err(fs_workflow_client::Refused::Forbidden("no-profile"))
        );
        let report = futures_executor::block_on(c.runner().run(&request, &RunInput::none(), None));
        assert!(matches!(report, RunReport::Refused { code, .. } if code.as_str() == "forbidden"));
    }
}
