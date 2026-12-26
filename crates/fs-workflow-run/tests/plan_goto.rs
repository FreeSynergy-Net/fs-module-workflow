//! Card N1 (Advisor1): a `then` that names no step of the plan is refused when the plan is read; it used to end the run as Done.

mod support;

use fs_workflow_run::{UnknownTask, read_plan};
use support::parsed;

#[test]
fn a_then_to_a_missing_step_is_refused_and_a_real_one_is_read() {
    let typo = "  - one:\n      call: act:1.0.0@rec\n      then: laast\n  - last:\n      call: act:1.0.0@rec\n";
    assert!(matches!(
        read_plan(&parsed(typo)),
        Err(UnknownTask::BadPart { part: "then", .. })
    ));
    let good = "  - one:\n      call: act:1.0.0@rec\n      then: last\n  - last:\n      call: act:1.0.0@rec\n";
    assert!(read_plan(&parsed(good)).is_ok());
    let case = "  - gate:\n      switch:\n        - yes:\n            when: '${ $context.gate.answer == \"yes\" }'\n            then: nowhere\n";
    assert!(read_plan(&parsed(case)).is_err());
}
