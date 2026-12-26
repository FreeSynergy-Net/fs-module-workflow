//! Rows of the program table: the rules of the contract between the package host and the workflow host.

use fs_core_value::{CheckedName as _, ProgramName};
use fs_workflow_programs::{
    Answer, Bounds, Generation, Origin, Owner, ProgramTable, Provenance, Reason, StageKey,
    SyncEntry, TableGeneration,
};

fn owner(kind: &str, package: &str) -> Owner {
    Owner {
        kind: kind.to_owned(),
        package: package.to_owned(),
    }
}
fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}
fn program(name: &str) -> ProgramName {
    ProgramName::parse(name).expect("a plain name")
}
fn seat() -> Provenance {
    Provenance {
        origin: Origin::Machine,
        seat: Some("packages".to_owned()),
        principal: "person:owner".to_owned(),
    }
}
const KEY: StageKey = StageKey([1; 16]);
const OTHER_KEY: StageKey = StageKey([2; 16]);

fn staged(table: &mut ProgramTable, who: &Owner, generation: u64, list: &[&str]) {
    assert_eq!(
        table.install(who, Generation(generation), KEY, &names(list), seat(), 0),
        Answer::Accepted
    );
}
fn active(table: &mut ProgramTable, who: &Owner, generation: u64, list: &[&str]) {
    staged(table, who, generation, list);
    assert_eq!(
        table.commit(who, Generation(generation), KEY),
        Answer::Accepted
    );
}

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

fn entry(who: &Owner, generation: u64, list: &[&str]) -> SyncEntry {
    SyncEntry {
        owner: who.clone(),
        generation: Generation(generation),
        programs: names(list),
    }
}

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

fn page(
    table: &mut ProgramTable,
    generation: u64,
    number: u32,
    pages: u32,
    entries: Vec<SyncEntry>,
) -> Answer {
    table.sync_page(
        TableGeneration(generation),
        number,
        pages,
        entries,
        &seat(),
        0,
    )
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
