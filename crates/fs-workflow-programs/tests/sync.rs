//! Rows of the program table: the whole-table sync and its pages.

use fs_workflow_programs::{Answer, Bounds, Generation, ProgramTable, Reason, TableGeneration};

mod common;
use common::*;

#[test]
fn a_sync_replaces_the_whole_table_and_drops_stages() {
    let (mut table, a, b) = (
        ProgramTable::default(),
        owner("rpm", "a"),
        owner("rpm", "b"),
    );
    active(&mut table, &a, 1, &["alpha"]);
    staged(&mut table, &b, 1, &["beta"]);
    assert_eq!(
        table.sync(TableGeneration(1), &[entry(&b, 2, &["gamma"])], &seat()),
        Answer::Accepted
    );
    assert_eq!(table.active_owner(&program("alpha")), None);
    assert_eq!(table.active_owner(&program("gamma")), Some(&b));
    assert_eq!(
        table.commit(&b, Generation(1), KEY),
        Answer::Refused(Reason::Stale)
    );
}

#[test]
fn a_late_old_sync_cannot_remove_a_newer_install() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    assert_eq!(
        table.sync(TableGeneration(5), &[], &seat()),
        Answer::Accepted
    );
    active(&mut table, &a, 7, &["alpha"]);
    assert_eq!(
        table.sync(TableGeneration(4), &[], &seat()),
        Answer::Refused(Reason::Stale)
    );
    assert_eq!(
        table.sync(TableGeneration(6), &[entry(&a, 6, &["alpha"])], &seat()),
        Answer::Refused(Reason::Stale)
    );
    assert_eq!(table.active_owner(&program("alpha")), Some(&a));
}

#[test]
fn a_sync_with_one_program_for_two_owners_changes_nothing() {
    let (mut table, a, b) = (
        ProgramTable::default(),
        owner("rpm", "a"),
        owner("rpm", "b"),
    );
    active(&mut table, &a, 1, &["alpha"]);
    let both = [entry(&a, 2, &["x"]), entry(&b, 1, &["x"])];
    assert_eq!(
        table.sync(TableGeneration(1), &both, &seat()),
        Answer::Refused(Reason::Owned)
    );
    assert_eq!(table.active_owner(&program("alpha")), Some(&a));
}

#[test]
fn a_package_removed_by_sync_cannot_come_back_with_a_lower_generation() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    active(&mut table, &a, 3, &["alpha"]);
    assert_eq!(
        table.sync(TableGeneration(1), &[], &seat()),
        Answer::Accepted
    );
    assert_eq!(
        table.install(&a, Generation(2), KEY, &names(&["alpha"]), seat(), 0),
        Answer::Refused(Reason::Stale)
    );
}

#[test]
fn nothing_changes_until_the_last_page_has_arrived() {
    let (mut table, a, b) = (
        ProgramTable::default(),
        owner("rpm", "a"),
        owner("rpm", "b"),
    );
    active(&mut table, &a, 1, &["alpha"]);
    assert_eq!(
        page(&mut table, 2, 2, 2, vec![entry(&b, 1, &["beta"])]),
        Answer::Accepted
    );
    assert_eq!(table.active_owner(&program("alpha")), Some(&a));
    assert_eq!(
        page(&mut table, 2, 1, 2, vec![entry(&a, 2, &["alpha", "gamma"])]),
        Answer::Accepted
    );
    assert_eq!(table.active_owner(&program("gamma")), Some(&a));
    assert_eq!(table.active_owner(&program("beta")), Some(&b));
}

#[test]
fn the_same_page_again_changes_nothing_and_a_different_one_is_refused() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    assert_eq!(
        page(&mut table, 1, 1, 2, vec![entry(&a, 1, &["alpha"])]),
        Answer::Accepted
    );
    assert_eq!(
        page(&mut table, 1, 1, 2, vec![entry(&a, 1, &["alpha"])]),
        Answer::Accepted
    );
    assert_eq!(
        page(&mut table, 1, 1, 2, vec![entry(&a, 1, &["beta"])]),
        Answer::Refused(Reason::Stale)
    );
}

#[test]
fn a_missing_page_leaves_the_old_table_and_the_pages_expire() {
    let (mut table, a) = (
        ProgramTable::new(Bounds {
            stage_seconds: 10,
            ..Bounds::default()
        }),
        owner("rpm", "a"),
    );
    active(&mut table, &a, 1, &["alpha"]);
    assert_eq!(page(&mut table, 2, 1, 2, vec![]), Answer::Accepted);
    table.expire(10);
    assert_eq!(
        table.sync_page(TableGeneration(2), 2, 2, vec![], &seat(), 10),
        Answer::Accepted
    );
    assert_eq!(table.active_owner(&program("alpha")), Some(&a));
}

#[test]
fn a_page_of_a_lower_table_generation_is_stale_and_a_newer_one_drops_the_old_pages() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    assert_eq!(page(&mut table, 5, 1, 2, vec![]), Answer::Accepted);
    assert_eq!(
        page(&mut table, 4, 1, 1, vec![]),
        Answer::Refused(Reason::Stale)
    );
    assert_eq!(
        page(&mut table, 6, 1, 1, vec![entry(&a, 1, &["alpha"])]),
        Answer::Accepted
    );
    assert_eq!(table.active_owner(&program("alpha")), Some(&a));
    assert_eq!(
        page(&mut table, 5, 2, 2, vec![]),
        Answer::Refused(Reason::Stale)
    );
}

#[test]
fn page_numbers_and_sizes_are_bounded() {
    let (mut table, a) = (
        ProgramTable::new(Bounds {
            sync_pages: 2,
            packages_per_page: 1,
            ..Bounds::default()
        }),
        owner("rpm", "a"),
    );
    for (number, pages) in [(0, 1), (2, 1), (1, 0), (1, 3)] {
        assert_eq!(
            page(&mut table, 1, number, pages, vec![]),
            Answer::Refused(Reason::Bound)
        );
    }
    let two = vec![entry(&a, 1, &["x"]), entry(&owner("rpm", "b"), 1, &["y"])];
    assert_eq!(
        page(&mut table, 1, 1, 1, two),
        Answer::Refused(Reason::Bound)
    );
}

#[test]
fn one_owner_on_two_pages_is_refused_whole() {
    let (mut table, a) = (ProgramTable::default(), owner("rpm", "a"));
    assert_eq!(
        page(&mut table, 1, 1, 2, vec![entry(&a, 1, &["x"])]),
        Answer::Accepted
    );
    assert_eq!(
        page(&mut table, 1, 2, 2, vec![entry(&a, 1, &["y"])]),
        Answer::Refused(Reason::Bound)
    );
    assert_eq!(table.active_owner(&program("x")), None);
}
