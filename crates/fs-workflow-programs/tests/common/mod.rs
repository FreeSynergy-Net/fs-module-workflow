//! Shared helpers of these rows.

#![allow(dead_code)]

use fs_core_value::{CheckedName as _, ProgramName};
use fs_workflow_programs::{
    Answer, Generation, Origin, Owner, ProgramTable, Provenance, StageKey, SyncEntry,
    TableGeneration,
};

pub fn owner(kind: &str, package: &str) -> Owner {
    Owner {
        kind: kind.to_owned(),
        package: package.to_owned(),
    }
}
pub fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}
pub fn program(name: &str) -> ProgramName {
    ProgramName::parse(name).expect("a plain name")
}
pub fn seat() -> Provenance {
    Provenance {
        origin: Origin::Machine,
        seat: Some("packages".to_owned()),
        principal: "person:owner".to_owned(),
    }
}
pub const KEY: StageKey = StageKey([1; 16]);
pub const OTHER_KEY: StageKey = StageKey([2; 16]);

pub fn staged(table: &mut ProgramTable, who: &Owner, generation: u64, list: &[&str]) {
    assert_eq!(
        table.install(who, Generation(generation), KEY, &names(list), seat(), 0),
        Answer::Accepted
    );
}
pub fn active(table: &mut ProgramTable, who: &Owner, generation: u64, list: &[&str]) {
    staged(table, who, generation, list);
    assert_eq!(
        table.commit(who, Generation(generation), KEY),
        Answer::Accepted
    );
}

pub fn entry(who: &Owner, generation: u64, list: &[&str]) -> SyncEntry {
    SyncEntry {
        owner: who.clone(),
        generation: Generation(generation),
        programs: names(list),
    }
}

pub fn page(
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
