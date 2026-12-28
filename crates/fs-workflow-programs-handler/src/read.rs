//! Pattern: Adapter – the parameters of a call as the typed values of the table. Anything that does not read is `bad-call`.

use fs_core_command::{Command, Mode, Param, Target};
use fs_core_value::{BasicValue as _, ObjectId, check_kebab};
use fs_workflow_programs::{Generation, Owner, StageKey, SyncEntry, TableGeneration};

/// The module whose words these are.
const MODULE: &str = "workflow";

/// A call read: the table generation every word carries, and what it asks.
pub struct Asked {
    pub table: TableGeneration,
    pub call: Call,
}

/// What a call asks, read.
pub enum Call {
    Install {
        owner: Owner,
        generation: Generation,
        key: StageKey,
        programs: Vec<String>,
    },
    Commit {
        owner: Owner,
        generation: Generation,
        key: StageKey,
    },
    Uninstall {
        owner: Owner,
        generation: Generation,
    },
    Sync {
        page: u32,
        pages: u32,
        entries: Vec<SyncEntry>,
    },
}

/// The call in `command`, or `None` when it is not one of the four words or a parameter does not read.
pub fn read(command: &Command) -> Option<Asked> {
    let Target::Word { module, word } = command.target() else {
        return None;
    };
    if command.mode() != Mode::Act || module.to_string() != MODULE {
        return None;
    }
    let param = |name: &str| {
        command
            .params()
            .iter()
            .find(|(key, _)| key.as_str() == name)
            .and_then(|(_, value)| match value {
                Param::Text(text) => Some(text.as_str()),
                Param::List(_) => None,
            })
    };
    let owner = || owner_of(param("kind")?, param("package")?);
    let generation = || param("generation")?.parse().ok().map(Generation);
    let table = TableGeneration(param("table-generation")?.parse().ok()?);
    let call = match word.to_string().as_str() {
        "install" => Some(Call::Install {
            owner: owner()?,
            generation: generation()?,
            key: key(param("key")?)?,
            programs: split(param("programs")?),
        }),
        "commit" => Some(Call::Commit {
            owner: owner()?,
            generation: generation()?,
            key: key(param("key")?)?,
        }),
        "uninstall" => Some(Call::Uninstall {
            owner: owner()?,
            generation: generation()?,
        }),
        "sync" => Some(Call::Sync {
            page: param("page")?.parse().ok()?,
            pages: param("pages")?.parse().ok()?,
            entries: param("packages")?
                .lines()
                .map(entry)
                .collect::<Option<_>>()?,
        }),
        _ => None,
    }?;
    Some(Asked { table, call })
}

/// The programs of one call: names separated by commas; an empty text is an empty list.
fn split(text: &str) -> Vec<String> {
    text.split(',')
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A key is an `ObjectId` (UUID v7, hyphenated text), a checked core value.
fn key(text: &str) -> Option<StageKey> {
    ObjectId::parse(text)
        .ok()
        .map(|id| StageKey(*id.as_bytes()))
}

/// One line of a sync: `kind TAB package TAB generation TAB programs`.
fn entry(line: &str) -> Option<SyncEntry> {
    let mut parts = line.split('\t');
    let (kind, package, generation, programs) =
        (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Some(SyncEntry {
        owner: owner_of(kind, package)?,
        generation: Generation(generation.parse().ok()?),
        programs: split(programs),
    })
}

/// The longest package id.
const PACKAGE_MAX: usize = 128;

/// An owner: the kind is a kebab word, the package id a plain text without spaces or control characters.
fn owner_of(kind: &str, package: &str) -> Option<Owner> {
    let plain = !package.is_empty()
        && package.len() <= PACKAGE_MAX
        && package
            .chars()
            .all(|c| !c.is_whitespace() && !c.is_control());
    (check_kebab(kind).is_ok() && plain).then(|| Owner {
        kind: kind.to_owned(),
        package: package.to_owned(),
    })
}
