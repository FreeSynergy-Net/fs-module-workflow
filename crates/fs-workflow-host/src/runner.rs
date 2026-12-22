//! Pattern: Facade – the run entry of the host: start a stored workflow by name on the caller's own link, about a typed subject.

use fs_kernel_interfaces::object::{Budget, Dispatch};
use fs_kernel_types::WorkflowName;
use fs_workflow_run::{CallTargets, RunReport, Runner, Subject, TaskRegistry};

use fs_object_host::RecordShelf;

use crate::{RunRequest, ShelfSource};

/// Pattern: Facade – reads the record of the name from the shelf (own wins) and runs it through the runner. It holds no rights and
/// takes no identity: the caller's link carries it, and the door behind the link judges every command (the host's default audience
/// of a generated word is people in person, so a run on a bot or AI seat is refused there, fail closed, until `Audience::not_ai()`
/// and the stamped initiator exist).
pub struct HostRunner<'a> {
    shelf: &'a dyn RecordShelf,
    tasks: &'a TaskRegistry,
    targets: &'a CallTargets,
    budget: Budget,
}

impl<'a> HostRunner<'a> {
    /// A run entry over `shelf` with the task objects, the call targets and the limits of its runs.
    #[must_use]
    pub fn new(
        shelf: &'a dyn RecordShelf,
        tasks: &'a TaskRegistry,
        targets: &'a CallTargets,
        budget: Budget,
    ) -> Self {
        Self {
            shelf,
            tasks,
            targets,
            budget,
        }
    }

    /// Starts the stored workflow `name` on `link`, about `subject`. A missing record is a refused run, never a silent skip.
    pub async fn start(
        &self,
        link: &dyn Dispatch,
        name: &WorkflowName,
        subject: Subject,
    ) -> RunReport {
        let source = ShelfSource::over(self.shelf);
        Runner::new(self.tasks, self.targets, link, &source, self.budget.clone())
            .run_with(name, subject)
            .await
    }

    /// Starts what a `workflow.run` command asked (already read at the edge by [`RunRequest::read`]) on `link`.
    pub async fn start_request(&self, link: &dyn Dispatch, request: RunRequest) -> RunReport {
        let name = request.name().clone();
        self.start(link, &name, request.into_subject()).await
    }
}
