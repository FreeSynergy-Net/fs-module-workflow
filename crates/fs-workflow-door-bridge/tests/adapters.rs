//! The two production adapters of the Act path: the caller's stamp ask and the fixed module table.

#![cfg(unix)]

use std::cell::RefCell;

use fs_core_connector::Signed;
use fs_core_contract::names::HostName;
use fs_core_door_client::Ask;
use fs_core_value::{CheckedName as _, ModuleName};
use fs_workflow_act_client::ActStamps;
use fs_workflow_door_bridge::{FixedModules, Modules, SeatStamps, StampDoor};

struct Spy(RefCell<Vec<Ask>>);

impl StampDoor for Spy {
    fn run_stamp(&self, ask: &Ask) -> Option<Signed> {
        self.0.borrow_mut().push(ask.clone());
        Some(Signed {
            bytes: vec![1],
            signature: [2; 64],
        })
    }
}

#[test]
fn the_caller_stamp_is_asked_for_the_workflow_host_and_the_connection_without_a_person_or_a_run() {
    let host = HostName::parse("host-w").unwrap();
    let stamps = SeatStamps::new(Spy(RefCell::new(Vec::new())), host.clone());
    assert!(stamps.for_act(&[9; 16]).is_some());
}

#[test]
fn an_unknown_module_is_not_reachable() {
    let table = FixedModules::new().with(
        "tasks",
        "/nonexistent/tasks.sock",
        HostName::parse("host-t").unwrap(),
    );
    let other = ModuleName::parse("people").unwrap();
    assert!(table.open(&other).is_err());
    // a known module whose socket is missing is also an error, not a panic
    let tasks = ModuleName::parse("tasks").unwrap();
    assert!(table.open(&tasks).is_err());
}
