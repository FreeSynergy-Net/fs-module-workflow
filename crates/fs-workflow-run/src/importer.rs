//! Pattern: Template Method over the PROFILE shape – the shipped record is the parent, a person's edit is the own layer.
//!
//! Precedence is OWN WINS over shipped (inherit / own / empty; empty = back to shipped); this is NOT the permit-profile floor rule
//! ("shipped wins over stored" of `ProfileSubject::shipped`), so that subject is not reused for it; the profile BASE is. The own layer
//! is written by a PERSON only (a human-only command); a run never writes a profile (`refuse_profile_write` stays). Rights and floors
//! stay in the door: an own workflow can choose a process, never widen a right.
//!
//! Nested `do` / `switch` bodies of a file become FLAT steps with ids made DETERMINISTICALLY from the path in the file (same file =
//! same ids, tested in S3).

use std::future::Future;
use std::pin::Pin;

use fs_interfaces::module::Refusal;
use fs_workflow::{Workflow, WorkflowName};

/// The shipped record of one workflow at one shipped version: the PARENT layer (§7a.11). It is refreshed on every new version and is
/// read-only for the person; the person's edit is the own layer on top; an empty own layer = back to shipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShippedLayer {
    /// The workflow as shipped (`foreignCount` read-only, `body` reserved and empty).
    pub workflow: Workflow,
    /// The package version it came with.
    pub version: fs_types::contract_name::CommandKey,
}

/// What an import did, per workflow, for the report.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Imported {
    /// A new shipped record was stored.
    Added(WorkflowName),
    /// The shipped parent was replaced by the newer version; the person's own layer was kept untouched.
    Refreshed(WorkflowName),
    /// Nothing changed.
    Unchanged(WorkflowName),
}

/// An import that is on its way.
pub type Importing<'a> = Pin<Box<dyn Future<Output = Result<Vec<Imported>, Refusal>> + 'a>>;

/// Pattern: Template Method + Port – the import step: stores the shipped layers of a checked reading (`fs-workflow-import-swf` reads
/// the files) into the store. It is started by a person or the package install, never by a run (`refuse_profile_write` applies);
/// it never touches an own layer.
pub trait Importer {
    /// Stores or refreshes the shipped layers.
    ///
    /// Must: replace the parent of a name by the newer version, keep every own layer, report each workflow as [`Imported`].
    fn import<'a>(&'a self, layers: &'a [ShippedLayer]) -> Importing<'a>;
}
