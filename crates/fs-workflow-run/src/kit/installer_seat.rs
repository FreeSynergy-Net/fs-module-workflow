//! Pattern: Fake (Test Double) – the install identity of the package install, for the kit and the tests only.

use fs_kernel_interfaces::module::{Refusal, kinds};

use crate::WriterRole;

/// Pattern: Fake – a [`WriterRole`] that may refresh the SHIPPED layer and never writes the OWN layer. Behind the opt-in `conformance`
/// feature only; it holds no connection identity and mints none. A real host implements [`WriterRole`] over its own stamped
/// install identity; nothing in a normal build can claim this role.
#[derive(Clone, Copy, Debug, Default)]
pub struct InstallerSeat;

impl WriterRole for InstallerSeat {
    fn may_refresh_shipped(&self) -> Result<(), Refusal> {
        Ok(())
    }

    fn may_write_own(&self) -> Result<(), Refusal> {
        Err(Refusal::saying(
            &kinds::FORBIDDEN,
            "the install identity refreshes the shipped layer only, never the own layer of a person",
        ))
    }

    fn may_bind_program(&self) -> Result<(), Refusal> {
        Ok(())
    }
}
