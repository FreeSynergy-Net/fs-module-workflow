//! Who the owner is until the person module serves on 0.7: a stand-in source.
//!
//! Pattern: Strategy (`LocalOwner`) - exchangeable source of the owner. Deviation (a known limit, CHECKLIST): the person module
//! of the 0.6 line cannot be linked into the 0.7 graph, so the id is DATA of this crate (`data/standin-owner.txt`), not the
//! person's "me". It does not weaken the door: the transport admits only the OS user of the service, and every connection of
//! that user acts for the owner. It goes away when the person module offers its installation source on 0.7.

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};

/// The text of the stand-in id, shipped as data.
const ID: &str = include_str!("../data/standin-owner.txt");

/// The stand-in source of the owner.
#[derive(Clone, Copy, Debug, Default)]
pub struct StandInOwner;

impl LocalOwner for StandInOwner {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        let id = Reference::parse(ID.trim()).map_err(|e| OwnerProblem::Invalid {
            reason: format!("data/standin-owner.txt: {e:?}"),
        })?;
        Ok(PersonRef {
            id,
            art: PersonArt::Person,
            abzug: None,
        })
    }
}

/// The owner of the sample data: the one sample person of the contract (nobody's real "me").
///
/// # Panics
/// Never: the stand-in id is a valid reference (a test holds it).
#[must_use]
pub fn sample_owner() -> PersonRef {
    StandInOwner
        .owner()
        .expect("the shipped id is a valid reference")
}
