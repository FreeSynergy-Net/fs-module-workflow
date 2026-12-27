//! Pattern: Adapter – the one `Starter` of the act handler.

use fs_core_value::ObjectId;
use fs_workflow_act::ActStart;
use fs_workflow_act_handler::{StartRefused, Starter};
use fs_workflow_runner::{CommandDeclarations, Origin, RunLog, Runner, Wire, plan_from_rows};

use crate::WorkflowRows;

/// Starts any workflow from its rows over a runner.
pub struct RunStarter<R, W, L, D> {
    rows: R,
    runner: Runner<W, L, D>,
}

impl<R, W, L, D> RunStarter<R, W, L, D> {
    /// A starter over the rows port and the runner.
    #[must_use]
    pub const fn new(rows: R, runner: Runner<W, L, D>) -> Self {
        Self { rows, runner }
    }

    /// The runner (a test reads what its ports saw).
    #[must_use]
    pub const fn runner(&self) -> &Runner<W, L, D> {
        &self.runner
    }
}

impl<V, R, W, L, D> Starter<V> for RunStarter<R, W, L, D>
where
    V: Origin,
    R: WorkflowRows,
    W: Wire<V>,
    L: RunLog,
    D: CommandDeclarations,
{
    fn start(&self, by: &V, what: &ActStart) -> Result<ObjectId, StartRefused> {
        let rows = self
            .rows
            .rows(&what.workflow)
            .map_err(|refused| StartRefused(refused.0))?
            .ok_or(StartRefused("workflow-unknown"))?;
        let plan = plan_from_rows(&rows).map_err(|refused| StartRefused(refused.code()))?;
        let report = self
            .runner
            .run(by, &plan, what)
            .map_err(|refused| StartRefused(refused.code()))?;
        Ok(report.run)
    }
}
