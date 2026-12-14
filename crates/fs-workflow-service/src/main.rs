//! The program `fs-workflow-service`: the composition root of the workflow module as a process of its own. Everything of the
//! start (the words, the socket, the heartbeat, the exit) is the shell of every module service; the module states
//! [`WorkflowModule`](fs_workflow_service::WorkflowModule).
//!
//! Pattern: Facade - one call. The one word of its own is `--sources DIR` (the folder of the flow files).

use std::io::Write as _;
use std::process::ExitCode;

use fs_kernel_service_shell::{Words, serve};
use fs_workflow_service::{Sources, StandInOwner, WorkflowModule, take_sources};

fn main() -> ExitCode {
    let mut err = std::io::stderr();
    let (sources, rest) = match take_sources(std::env::args_os().skip(1).collect()) {
        Ok(taken) => taken,
        Err(why) => {
            let _ = writeln!(err, "fs-workflow-service: {why}");
            return ExitCode::from(2);
        }
    };
    let module = WorkflowModule::new(sources.unwrap_or_else(Sources::shipped));
    serve(
        &module,
        rest.into_iter().collect::<Words>(),
        &StandInOwner,
        &mut err,
    )
}
