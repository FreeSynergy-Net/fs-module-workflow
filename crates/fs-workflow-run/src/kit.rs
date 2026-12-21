//! Pattern: Conformance Kit – the rows every implementor of the runner's traits must pass (signatures only in the interface slice).

use crate::{CallTarget, Importer, Task, TaskRegistry, WorkflowSource};

/// Row `task.key-is-standard`: the key of a [`Task`] is a task key of `fs-workflow` (`StepKindWord::shipped`), nothing else.
pub fn task_key_is_standard(task: &dyn Task) {
    let _ = task;
    todo!("WR-S1 kit: parse the key with StepKindWord")
}

/// Row `registry.fails-closed`: a workflow with a `Foreign` step or a key without an object is refused before the first step.
pub fn registry_fails_closed(registry: &TaskRegistry) {
    let _ = registry;
    todo!("WR-S1 kit")
}

/// Row `run.open-is-never-yes`: an operator answering `Open` ends the run as `Waiting`; no later step ran.
pub fn open_is_never_yes(target: &dyn CallTarget) {
    let _ = target;
    todo!("WR-S1 kit")
}

/// Row `run.holds-no-rights`: the runner sends only through the link it was given; a refusal of the door ends the run as `Refused`.
pub fn run_holds_no_rights(source: &dyn WorkflowSource) {
    let _ = source;
    todo!("WR-S1 kit")
}

/// Row `import.keeps-own-layer`: a refresh replaces the shipped parent and never touches an own layer; empty own layer = shipped.
pub fn import_keeps_own_layer(importer: &dyn Importer) {
    let _ = importer;
    todo!("WR-S3 kit")
}
