//! The fakes of the start rules: the repositories, the allow list, the consents, the seats, and a source of workflows that changes.

#![allow(dead_code)]

use std::cell::Cell;

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_types::{CheckedName as _, WorkflowName};
use fs_workflow::Workflow;
use fs_workflow_door::{AiSeats, AllowList, Consents, Subjects};
use fs_workflow_run::{ConsentStart, Plan, Reading, RecordName, WorkflowDigest, WorkflowSource};

use super::Files;

pub const FLOW: &str = "object.update.direct";
pub const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
pub const SEAT: &str = "seat-1";

pub struct Known(pub Vec<&'static str>);
impl Subjects for Known {
    fn resolves<'a>(&'a self, subject: &'a RecordName) -> Reading<'a, bool> {
        Box::pin(std::future::ready(Ok(self.0.contains(&subject.as_str()))))
    }
}

pub struct Broken;
impl Subjects for Broken {
    fn resolves<'a>(&'a self, _: &'a RecordName) -> Reading<'a, bool> {
        Box::pin(std::future::ready(Err(Refusal::forbidden("store-down"))))
    }
}

/// The list holds at most one digest.
pub struct Allowed(pub Option<WorkflowDigest>);
impl AllowList for Allowed {
    fn allows<'a>(&'a self, _: &'a WorkflowName, digest: &'a WorkflowDigest) -> Reading<'a, bool> {
        Box::pin(std::future::ready(Ok(self.0.as_ref() == Some(digest))))
    }
}

/// Each consent is granted for exactly one start.
pub struct Granted(pub Vec<(&'static str, ConsentStart)>);
impl Consents for Granted {
    fn valid<'a>(&'a self, consent: &'a RecordName, start: &'a ConsentStart) -> Reading<'a, bool> {
        let valid = self
            .0
            .iter()
            .any(|(name, granted)| *name == consent.as_str() && granted == start);
        Box::pin(std::future::ready(Ok(valid)))
    }
}

/// What the host says about the seat: an AI or not, or that it cannot tell, or that it cannot name it.
#[derive(Clone, Copy)]
pub enum Seats {
    Ai,
    NotAi,
    CannotTell,
    NoName,
}
impl AiSeats for Seats {
    fn is_ai<'a>(&'a self, _: &'a fs_rpc::Seat) -> Reading<'a, bool> {
        let said = match self {
            Self::Ai => Ok(true),
            Self::CannotTell => Err(Refusal::forbidden("host-cannot-tell")),
            Self::NotAi | Self::NoName => Ok(false),
        };
        Box::pin(std::future::ready(said))
    }

    fn key_of(&self, _: &fs_rpc::Seat) -> Option<String> {
        (!matches!(self, Self::NoName)).then(|| SEAT.to_owned())
    }
}

pub fn flow_name() -> WorkflowName {
    WorkflowName::parse(FLOW).expect("a name")
}

pub fn digest_of_flow() -> WorkflowDigest {
    let workflow = futures_executor::block_on(Files.workflow(&flow_name()))
        .expect("read")
        .expect("a workflow");
    WorkflowDigest::of(&Plan::read(&workflow).expect("a plan")).expect("a digest")
}

/// The start a consent is granted for: this seat, the flow at its digest, the repository, the commit.
pub fn start_of(subject: &str, commit: &str) -> ConsentStart {
    ConsentStart {
        seat: Some(SEAT.to_owned()),
        workflow: flow_name(),
        digest: digest_of_flow(),
        subject: Some(RecordName::of(subject)),
        commit: fs_workflow_run::CommitId::parse(commit),
    }
}

/// Serves the files, but from the n-th read on another workflow under the same name (the source changes between the check and the run).
pub struct Changing {
    pub from_read: usize,
    pub reads: Cell<usize>,
}
impl WorkflowSource for Changing {
    fn workflow<'a>(&'a self, name: &'a WorkflowName) -> Reading<'a, Option<Workflow>> {
        self.reads.set(self.reads.get() + 1);
        if self.reads.get() < self.from_read {
            return Files.workflow(name);
        }
        let other = WorkflowName::parse("object.create.direct").expect("a name");
        Box::pin(async move { Files.workflow(&other).await })
    }
}
