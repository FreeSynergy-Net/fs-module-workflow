//! Pattern: Value Object (data read once) – the namespaces a `call` may name, from `data/call-namespaces.txt`, and the facts of a step that calls one.

use fs_kernel_types::CheckedName as _;
use fs_workflow::{ActorType, CallRef, GateName, Step, StepActor, TaskKind};

/// How a namespace is served.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// A module command, sent over the caller's link.
    Command,
    /// An operator that decides yes, no or open.
    Operator,
}

/// One namespace of the data file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Namespace {
    /// The name as a `call` writes it after the `@`.
    pub key: &'static str,
    /// How it is served.
    pub sort: Sort,
    /// Who does a step that calls it.
    pub actor: StepActor,
    /// The AS2 type of that actor.
    pub actor_type: ActorType,
    /// Objective or subjective.
    pub task_kind: TaskKind,
    /// The gate such a step stands behind.
    pub gate: GateName,
}

/// The facts of a step that is a `switch`: nobody decides, the machine reads typed values.
pub fn switch_facts(step: &mut Step) {
    step.actor = Some(StepActor::Machine);
    step.actor_type = Some(ActorType::Service);
    step.task_kind = Some(TaskKind::Objective);
    step.gate = GateName::parse("none").ok();
}

/// Sets actor, actor type, kind and gate of `step` from the namespace of its call (the facts column of the data file). A flow file never
/// says them: they are derived, never read from a data file.
///
/// # Errors
/// The namespace of the call when it is not listed (the plan has no target for it and is refused).
pub fn derive_facts(step: &mut Step, call: &CallRef) -> Result<(), String> {
    let namespace = namespaces()
        .into_iter()
        .find(|n| n.key == call.namespace())
        .ok_or_else(|| call.namespace().to_owned())?;
    step.actor = Some(namespace.actor);
    step.actor_type = Some(namespace.actor_type);
    step.task_kind = Some(namespace.task_kind);
    step.gate = Some(namespace.gate);
    Ok(())
}

/// The gate words this table may use. Which gates exist beyond `none` is data of the edit slice (the `ConditionSpec`, not built yet): until it
/// exists a gate word that is well formed but not listed here is refused when the file is read (fail closed, a typo never loads).
const KNOWN_GATES: [&str; 1] = ["none"];

const DATA: &str = include_str!("../data/call-namespaces.txt");

/// The namespaces of the data file, in file order.
///
/// # Panics
/// Never in a built crate: the data file ships with the crate and a test reads it.
#[must_use]
pub fn namespaces() -> Vec<Namespace> {
    read_namespaces(DATA)
}

fn known_gate(word: &str) -> GateName {
    assert!(
        KNOWN_GATES.contains(&word),
        "unknown gate `{word}` in call-namespaces.txt"
    );
    GateName::parse(word).expect("a gate name")
}

fn read_namespaces(data: &'static str) -> Vec<Namespace> {
    data.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let mut words = line.split_whitespace();
            let (
                Some(key),
                Some(sort),
                Some(actor),
                Some(actor_type),
                Some(kind),
                Some(gate),
                None,
            ) = (
                words.next(),
                words.next(),
                words.next(),
                words.next(),
                words.next(),
                words.next(),
                words.next(),
            )
            else {
                panic!("`<namespace> <sort> <actor> <actor-type> <kind> <gate>`: {line}");
            };
            let sort = match sort {
                "command" => Sort::Command,
                "operator" => Sort::Operator,
                other => panic!("unknown sort `{other}` in call-namespaces.txt"),
            };
            Namespace {
                key,
                sort,
                actor: StepActor::from_marker(actor).expect("an actor word"),
                actor_type: ActorType::parse(actor_type).expect("an actor type"),
                task_kind: TaskKind::parse(kind).expect("a task kind"),
                gate: known_gate(gate),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::read_namespaces;

    #[test]
    fn every_line_of_the_data_file_loads() {
        assert_eq!(super::namespaces().len(), 6);
    }

    #[test]
    #[should_panic(expected = "unknown gate")]
    fn a_misspelt_gate_word_is_refused_at_load_never_read_as_no_gate() {
        let _ = read_namespaces("fs command machine Service objective Not_A_Gate\n");
    }

    #[test]
    #[should_panic(expected = "unknown gate")]
    fn a_well_formed_but_unknown_gate_word_is_refused_at_load() {
        let _ = read_namespaces("fs command machine Service objective confrm\n");
    }
}
