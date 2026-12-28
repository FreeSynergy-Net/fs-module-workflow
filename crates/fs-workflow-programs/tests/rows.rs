//! Rows of the program table: install, commit, uninstall and the owners of the programs.

use fs_workflow_programs::{Answer, Bounds, Generation, Origin, ProgramTable, Provenance, Reason};

mod common;
use common::*;

#[test]
fn a_staged_list_is_not_active_until_commit() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    staged(&mut table, &a, 1, &["alpha"]);
    assert_eq!(table.active_owner(&program("alpha")), None);
    assert_eq!(table.commit(&a, Generation(1), KEY), Answer::Accepted);
    assert_eq!(table.active_owner(&program("alpha")), Some(&a));
}

#[test]
fn the_same_install_and_the_same_commit_again_change_nothing() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    active(&mut table, &a, 1, &["alpha"]);
    assert_eq!(table.commit(&a, Generation(1), KEY), Answer::Accepted);
    staged(&mut table, &a, 1, &["alpha"]);
    assert_eq!(
        table.install(&a, Generation(1), KEY, &names(&["alpha"]), seat(), 5),
        Answer::Accepted
    );
}

#[test]
fn a_commit_with_no_matching_stage_is_refused() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    assert_eq!(
        table.commit(&a, Generation(1), KEY),
        Answer::Refused(Reason::UnknownStage)
    );
    staged(&mut table, &a, 1, &["alpha"]);
    assert_eq!(
        table.commit(&a, Generation(1), OTHER_KEY),
        Answer::Refused(Reason::UnknownStage)
    );
    assert_eq!(
        table.commit(&a, Generation(2), KEY),
        Answer::Refused(Reason::UnknownStage)
    );
}

#[test]
fn a_lower_generation_is_stale_for_install_commit_and_uninstall() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    active(&mut table, &a, 5, &["alpha"]);
    assert_eq!(
        table.install(&a, Generation(4), KEY, &names(&["alpha"]), seat(), 0),
        Answer::Refused(Reason::Stale)
    );
    assert_eq!(
        table.commit(&a, Generation(4), KEY),
        Answer::Refused(Reason::Stale)
    );
    assert_eq!(
        table.uninstall(&a, Generation(4)),
        Answer::Refused(Reason::Stale)
    );
    assert_eq!(table.active_owner(&program("alpha")), Some(&a));
}

#[test]
fn an_uninstall_removes_the_lists_and_keeps_a_tombstone() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    active(&mut table, &a, 3, &["alpha"]);
    assert_eq!(table.uninstall(&a, Generation(4)), Answer::Accepted);
    assert_eq!(table.active_owner(&program("alpha")), None);
    assert_eq!(
        table.install(&a, Generation(3), KEY, &names(&["alpha"]), seat(), 0),
        Answer::Refused(Reason::Stale)
    );
    assert_eq!(
        table.install(&a, Generation(5), KEY, &names(&["alpha"]), seat(), 0),
        Answer::Accepted
    );
}

#[test]
fn an_unknown_package_uninstalls_as_accepted() {
    let mut table = ProgramTable::default();
    assert_eq!(
        table.uninstall(&owner("rpm", "nobody"), Generation(1)),
        Answer::Accepted
    );
}

#[test]
fn a_program_of_another_owner_refuses_the_whole_call_and_changes_nothing() {
    let (mut table, a, b) = (
        ProgramTable::default(),
        owner("rpm", "a"),
        owner("rpm", "b"),
    );
    active(&mut table, &a, 1, &["alpha"]);
    assert_eq!(
        table.install(
            &b,
            Generation(1),
            KEY,
            &names(&["free", "alpha"]),
            seat(),
            0
        ),
        Answer::Refused(Reason::Owned)
    );
    assert_eq!(
        table.commit(&b, Generation(1), KEY),
        Answer::Refused(Reason::UnknownStage)
    );
    assert_eq!(table.active_owner(&program("free")), None);
}

#[test]
fn a_staged_program_of_another_owner_is_also_held() {
    let (mut table, a, b) = (
        ProgramTable::default(),
        owner("rpm", "a"),
        owner("rpm", "b"),
    );
    staged(&mut table, &a, 1, &["alpha"]);
    assert_eq!(
        table.install(&b, Generation(1), KEY, &names(&["alpha"]), seat(), 0),
        Answer::Refused(Reason::Owned)
    );
}

#[test]
fn the_same_package_id_under_two_kinds_is_two_owners() {
    let (mut table, rpm, deb) = (
        ProgramTable::default(),
        owner("rpm", "a"),
        owner("deb", "a"),
    );
    active(&mut table, &rpm, 1, &["alpha"]);
    assert_eq!(
        table.install(&deb, Generation(1), KEY, &names(&["alpha"]), seat(), 0),
        Answer::Refused(Reason::Owned)
    );
}

#[test]
fn a_replace_of_the_same_owner_may_keep_its_own_programs() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    active(&mut table, &a, 1, &["alpha"]);
    assert_eq!(
        table.install(
            &a,
            Generation(2),
            OTHER_KEY,
            &names(&["alpha", "beta"]),
            seat(),
            0
        ),
        Answer::Accepted
    );
    assert_eq!(table.commit(&a, Generation(2), OTHER_KEY), Answer::Accepted);
    assert_eq!(table.active_owner(&program("beta")), Some(&a));
}

#[test]
fn too_many_programs_or_a_bad_name_is_a_bound() {
    let mut table = ProgramTable::new(Bounds {
        programs_per_package: 2,
        stage_seconds: 10,
        ..Bounds::default()
    });
    let a = owner("rpm", "a");
    for bad in [
        names(&["a", "b", "c"]),
        names(&["Alpha"]),
        names(&[""]),
        names(&["a-name-of-more-than-thirty-two-bytes"]),
        names(&["fs-prefixed"]),
    ] {
        assert_eq!(
            table.install(&a, Generation(1), KEY, &bad, seat(), 0),
            Answer::Refused(Reason::Bound)
        );
    }
}

#[test]
fn a_stage_nobody_commits_expires() {
    let (mut table, a) = (
        ProgramTable::new(Bounds {
            stage_seconds: 10,
            ..Bounds::default()
        }),
        owner("rpm", "a"),
    );
    staged(&mut table, &a, 1, &["alpha"]);
    table.expire(9);
    assert_eq!(table.commit(&a, Generation(1), KEY), Answer::Accepted);
    staged(&mut table, &owner("rpm", "b"), 1, &["beta"]);
    table.expire(10);
    assert_eq!(
        table.commit(&owner("rpm", "b"), Generation(1), KEY),
        Answer::Refused(Reason::UnknownStage)
    );
}

#[test]
fn the_provenance_of_an_install_stays_visible() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    let job = Provenance {
        origin: Origin::Ai,
        seat: Some("helper".to_owned()),
        principal: "person:owner".to_owned(),
    };
    assert_eq!(
        table.install(&a, Generation(1), KEY, &names(&["alpha"]), job.clone(), 0),
        Answer::Accepted
    );
    assert_eq!(table.commit(&a, Generation(1), KEY), Answer::Accepted);
    assert_eq!(table.provenance(&a), Some(&job));
}
