//! Pattern: Template Method (the order of the Act path is fixed here; the gate, the workflows and the starter are plugged in).

use fs_core_connector::{Answer, Handler};
use fs_workflow_act::{read_act, workflow_of};

use crate::answer::{WORKFLOW_MISSING, refused_command, refused_with, started};
use crate::{Gate, Starter, Workflows};

/// The Act handler of the workflow host.
pub struct ActHandler<G, W, S> {
    gate: G,
    workflows: W,
    starter: S,
}

impl<G, W, S> ActHandler<G, W, S> {
    /// The starter this handler runs through (a test reads what it saw).
    #[must_use]
    pub const fn starter(&self) -> &S {
        &self.starter
    }

    /// A handler over its three ports.
    #[must_use]
    pub const fn new(gate: G, workflows: W, starter: S) -> Self {
        Self {
            gate,
            workflows,
            starter,
        }
    }
}

impl<V, G: Gate<V>, W: Workflows, S: Starter<V>> Handler<V> for ActHandler<G, W, S> {
    fn handle(&self, call: &V, body: &[u8]) -> Answer {
        if let Err(code) = self.gate.admits(call) {
            return Answer::Refused(code);
        }
        let name = match workflow_of(body) {
            Ok(name) => name,
            Err(why) => return refused_command(why),
        };
        let Some(declared) = self.workflows.declared_inputs(&name) else {
            return refused_with(WORKFLOW_MISSING);
        };
        let what = match read_act(body, &declared) {
            Ok(what) => what,
            Err(why) => return refused_command(why),
        };
        match self.starter.start(call, &what) {
            Ok(run) => started(run),
            Err(why) => refused_with(why.0),
        }
    }
}
