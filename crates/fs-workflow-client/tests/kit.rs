//! The kit rows run against the fake door (the real adapter runs the same rows on the new interface line).

use fs_workflow_client::{FakeDoor, Permit, kit};

fn starter() -> Permit {
    kit::permit(&["records.read", "run.start"], 10)
}

#[test]
fn an_ai_seat_cannot_start() {
    kit::an_ai_seat_cannot_start(&FakeDoor::new(starter(), 3));
}

#[test]
fn a_bot_and_a_module_cannot_start() {
    kit::a_bot_and_a_module_cannot_start(&FakeDoor::new(starter(), 3));
}

#[test]
fn a_person_starts_a_first_run() {
    kit::a_person_starts_a_first_run(&FakeDoor::new(starter(), 3));
}

#[test]
fn a_wider_request_gains_nothing() {
    kit::a_wider_request_gains_nothing(&FakeDoor::new(starter(), 3), &starter());
}

#[test]
fn a_child_run_needs_the_start_command_and_stays_within_the_parent() {
    kit::a_child_run_needs_the_start_command_and_stays_within_the_parent(&FakeDoor::new(
        starter(),
        3,
    ));
}

#[test]
fn a_forged_in_run_seat_is_refused() {
    kit::a_forged_in_run_seat_is_refused(&FakeDoor::new(starter(), 3));
}

#[test]
fn the_fourth_level_of_runs_is_refused() {
    kit::the_fourth_level_of_runs_is_refused(&FakeDoor::new(starter(), 3));
}
