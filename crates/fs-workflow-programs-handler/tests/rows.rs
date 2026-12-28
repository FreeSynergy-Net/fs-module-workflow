//! Rows of the install push handler: the seat decides first, the words read strictly, the table answers whole.

use fs_core_connector::Handler;
use fs_core_value::CheckedName as _;
use fs_workflow_programs::{Bounds, Origin, Provenance};
use fs_workflow_programs_handler::ProgramsHandler;
use std::cell::Cell;
use std::rc::Rc;

mod common;
use common::*;

#[test]
fn install_then_commit_makes_the_programs_active() {
    let h = handler();
    assert_eq!(install(&h, &HOST, "a", "1", "alpha,beta"), "accepted");
    assert!(h.with_table(|t| {
        t.active_owner(&fs_core_value::ProgramName::parse("alpha").unwrap())
            .is_none()
    }));
    assert_eq!(commit(&h, "a", "1"), "accepted");
    assert!(h.with_table(|t| {
        t.active_owner(&fs_core_value::ProgramName::parse("beta").unwrap())
            .is_some()
    }));
}

#[test]
fn another_seat_with_the_same_words_is_not_your_seat_and_nothing_changes() {
    let h = handler();
    let other = Caller {
        package_host: false,
        origin: Origin::Machine,
    };
    assert_eq!(install(&h, &other, "a", "1", "alpha"), "not-your-seat");
    assert_eq!(commit(&h, "a", "1"), "unknown-stage");
}

#[test]
fn a_call_that_does_not_read_is_bad_call() {
    let h = handler();
    for params in [
        vec![
            ("kind", "rpm"),
            ("package", "a"),
            ("generation", "x"),
            ("key", KEY),
            ("programs", "alpha"),
        ],
        vec![
            ("kind", "rpm"),
            ("package", "a"),
            ("generation", "1"),
            ("key", "short"),
            ("programs", "alpha"),
        ],
        vec![
            ("package", "a"),
            ("generation", "1"),
            ("key", KEY),
            ("programs", "alpha"),
        ],
        vec![
            ("kind", "RPM"),
            ("package", "a"),
            ("generation", "1"),
            ("key", KEY),
            ("programs", "alpha"),
        ],
        vec![
            ("kind", "rpm"),
            ("package", "a b"),
            ("generation", "1"),
            ("key", KEY),
            ("programs", "alpha"),
        ],
    ] {
        assert_eq!(
            code(&h.handle(&HOST, &call("install", &params))),
            "bad-call"
        );
    }
    assert_eq!(code(&h.handle(&HOST, &call("remove-all", &[]))), "bad-call");
    assert_eq!(code(&h.handle(&HOST, b"not a command")), "bad-call");
}

#[test]
fn the_refusals_of_the_table_come_back_by_name() {
    let h = handler();
    assert_eq!(install(&h, &HOST, "a", "5", "alpha"), "accepted");
    assert_eq!(commit(&h, "a", "5"), "accepted");
    assert_eq!(install(&h, &HOST, "a", "4", "alpha"), "stale");
    assert_eq!(install(&h, &HOST, "b", "1", "alpha"), "owned");
    assert_eq!(install(&h, &HOST, "b", "1", "Bad_Name"), "bound");
    assert_eq!(commit(&h, "b", "1"), "unknown-stage");
}

#[test]
fn a_stage_older_than_the_bound_is_gone_at_the_next_call() {
    let now = Rc::new(Cell::new(0));
    let h = ProgramsHandler::new(
        Seats,
        Ticks(now.clone()),
        Bounds {
            stage_seconds: 10,
            ..Bounds::default()
        },
    );
    assert_eq!(install(&h, &HOST, "a", "1", "alpha"), "accepted");
    now.set(11);
    assert_eq!(commit(&h, "a", "1"), "unknown-stage");
}

#[test]
fn the_provenance_of_a_job_behind_the_call_is_kept() {
    let h = handler();
    let job = Caller {
        package_host: true,
        origin: Origin::Ai,
    };
    assert_eq!(install(&h, &job, "a", "1", "alpha"), "accepted");
    assert_eq!(commit(&h, "a", "1"), "accepted");
    let kept = h.with_table(|t| {
        t.provenance(&fs_workflow_programs::Owner {
            kind: "rpm".into(),
            package: "a".into(),
        })
        .cloned()
    });
    assert_eq!(
        kept,
        Some(Provenance {
            origin: Origin::Ai,
            seat: Some("packages".to_owned()),
            principal: "person:owner".to_owned()
        })
    );
}
