//! Pattern: Strategy (the module-command target) – a `call` of a module command goes over the caller's own link; the kind and the
//! activity come from the command's own declaration, never from the workflow.

use fs_interfaces::module::{Declaration, Refusal, Value, kinds};
use fs_interfaces::object::{Command, Dispatch, Keyed};
use fs_workflow::CallRef;

use crate::{CallTarget, Called, Calling};

/// The argument that names the record the command is about: the identity the base kind `Object` brings (every kind extends it).
const RECORD: &str = "id";

/// Pattern: Strategy – one namespace whose calls are module commands. It holds the declaration of the module that owns the
/// commands of this namespace (the namespaces `fs`, `forms` and `notification` are three of these, each over its own module's declaration).
/// It sends; the door behind the link judges and stamps the caller.
pub struct CommandTarget {
    namespace: &'static str,
    declaration: Declaration,
    prefix: Option<String>,
}

impl CommandTarget {
    /// The target of `namespace` over the commands `declaration` declares.
    #[must_use]
    pub fn new(namespace: &'static str, declaration: Declaration) -> Self {
        Self {
            namespace,
            declaration,
            prefix: None,
        }
    }

    /// With the command prefix of the subject's kind (`workflow`): a call of the word `create` finds `workflow.create` when no
    /// command is declared under the bare word. This is how a workflow bound on `Object` serves every kind: the workflow says the
    /// word, the declaration of the subject's kind says the command.
    #[must_use]
    pub fn for_subject(mut self, prefix: &str) -> Self {
        self.prefix = Some(prefix.to_owned());
        self
    }

    fn facts(&self, function: &str) -> Option<&fs_interfaces::module::CommandFacts> {
        self.declaration.get(function).or_else(|| {
            let prefix = self.prefix.as_deref()?;
            self.declaration.get(&format!("{prefix}.{function}"))
        })
    }
}

impl Keyed for CommandTarget {
    fn key(&self) -> &'static str {
        self.namespace
    }
}

impl CallTarget for CommandTarget {
    fn call<'a>(
        &'a self,
        call: &'a CallRef,
        with: &'a [Value],
        link: &'a dyn Dispatch,
    ) -> Calling<'a> {
        Box::pin(async move {
            let facts = self.facts(call.function()).ok_or_else(|| {
                Refusal::saying(
                    &kinds::UNKNOWN_COMMAND,
                    "this namespace declares no such command",
                )
            })?;
            let mut command = Command::new(facts.kind.clone(), &facts.activity, &facts.key);
            for value in with {
                if value.path == RECORD {
                    command = command.on(&value.text);
                } else {
                    command.what.args.push(value.clone());
                }
            }
            link.send(command).await.map(Called::applied)
        })
    }
}
