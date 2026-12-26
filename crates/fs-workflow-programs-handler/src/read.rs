//! Pattern: Adapter – the parameters of a call as the typed values of the table. Anything that does not read is `bad-call`.

use fs_core_command::{Command, Mode, Target};
use fs_workflow_programs::{Generation, Owner, StageKey, SyncEntry, TableGeneration};

/// The module whose words these are.
const MODULE: &str = "workflow";

/// What a call asks, read.
pub enum Call {
    Install { owner: Owner, generation: Generation, key: StageKey, programs: Vec<String> },
    Commit { owner: Owner, generation: Generation, key: StageKey },
    Uninstall { owner: Owner, generation: Generation },
    Sync { table: TableGeneration, entries: Vec<SyncEntry> },
}

/// The call in `command`, or `None` when it is not one of the four words or a parameter does not read.
pub fn read(command: &Command) -> Option<Call> {
    let Target::Word { module, word } = command.target() else { return None };
    if command.mode() != Mode::Act || module.to_string() != MODULE {
        return None;
    }
    let param = |name: &str| command.params().iter().find(|(key, _)| key.as_str() == name).map(|(_, value)| value.as_str());
    let owner = || Some(Owner { kind: param("kind")?.to_owned(), package: param("package")?.to_owned() });
    let generation = || param("generation")?.parse().ok().map(Generation);
    match word.to_string().as_str() {
        "install" => Some(Call::Install {
            owner: owner()?,
            generation: generation()?,
            key: key(param("key")?)?,
            programs: split(param("programs")?),
        }),
        "commit" => Some(Call::Commit { owner: owner()?, generation: generation()?, key: key(param("key")?)? }),
        "uninstall" => Some(Call::Uninstall { owner: owner()?, generation: generation()? }),
        "sync" => Some(Call::Sync {
            table: TableGeneration(param("table-generation")?.parse().ok()?),
            entries: param("packages")?.lines().map(entry).collect::<Option<_>>()?,
        }),
        _ => None,
    }
}

/// The programs of one call: names separated by commas; an empty text is an empty list.
fn split(text: &str) -> Vec<String> {
    text.split(',').filter(|name| !name.is_empty()).map(str::to_owned).collect()
}

/// A key is 32 hex digits (128 bits).
fn key(text: &str) -> Option<StageKey> {
    if text.len() != 32 {
        return None;
    }
    let mut bytes = [0_u8; 16];
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(at * 2..at * 2 + 2)?, 16).ok()?;
    }
    Some(StageKey(bytes))
}

/// One line of a sync: `kind TAB package TAB generation TAB programs`.
fn entry(line: &str) -> Option<SyncEntry> {
    let mut parts = line.split('\t');
    let (kind, package, generation, programs) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Some(SyncEntry {
        owner: Owner { kind: kind.to_owned(), package: package.to_owned() },
        generation: Generation(generation.parse().ok()?),
        programs: split(programs),
    })
}
