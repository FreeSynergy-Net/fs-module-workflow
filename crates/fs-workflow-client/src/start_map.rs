//! What an `ActionStarter` of the display says in the words of this crate, and back.
//!
//! Pattern: Adapter (the pure half) – the display's port (`fs-components-actions`: `ActionStarter::start(&Start) -> Outcome`) is
//! implemented by a thin struct over [`crate::RunWorkflow`]; this module holds everything that struct needs apart from the port's
//! own types, so the implementer is a few lines once the actions crate stands on the same kernel line (it is not published yet).
//! The workflow comes from the offer, never from the caller's text; the target is the record the press was about; the texts of
//! the outcome are NAMES of text objects (`<workflow>.<code>`), never sentences.

use fs_kernel_interfaces::module::TargetType;
use fs_kernel_interfaces::object::OffersScope;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::contract_name::WorkflowName;

use crate::{RunInput, RunReport, RunTarget, StartRequest};

/// The request and the input of a press: the workflow the offer named, about the kind and the record of the scope.
#[must_use]
pub fn request_of(workflow: &WorkflowName, on: &OffersScope) -> (StartRequest, RunInput) {
    let kind = TargetType::parse(on.kind().as_str());
    let input = match (kind, on.record()) {
        (Some(kind), Some(record)) => RunInput::none().about(RunTarget::new(kind, record.clone())),
        (Some(kind), None) => RunInput::none().about(RunTarget::of_kind(kind)),
        (None, _) => RunInput::none(),
    };
    (StartRequest::new(workflow.clone()), input)
}

/// How a run came out, for the display: the name of the text object to show, or that it waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// It ran to its end; the text object `<workflow>.<code>`.
    Done(String),
    /// A step or the door refused; the text object `<workflow>.<code>`.
    Refused(String),
    /// It waits for a person.
    Waiting,
}

/// The outcome of `report` for the workflow `workflow`.
#[must_use]
pub fn shown_of(workflow: &WorkflowName, report: &RunReport) -> Shown {
    match report {
        RunReport::Done { code, .. } => Shown::Done(text_of(workflow, code)),
        RunReport::Refused { code, .. } => Shown::Refused(text_of(workflow, code)),
        _ => Shown::Waiting,
    }
}

fn text_of(workflow: &WorkflowName, code: &fs_kernel_types::CommandWord) -> String {
    format!("{}.{}", workflow.as_str(), code.as_str())
}
