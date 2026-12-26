//! Pattern: Strategy (Capability) – what a writer identity may do to a layered workflow record; the ONE place the rights of a writer
//! are decided (the door of the record).
//!
//! Two layers, two rights: a writer may REFRESH the SHIPPED layer (the parent) and/or WRITE the OWN layer (a person's edit). The
//! package install refreshes the shipped layer under an install identity and never writes an own layer; a person may do both; a run,
//! a bot or an AI seat may do neither (floor: stricter yes, weaker never). Outside code TELLS the role what it wants and gets
//! yes or a refusal; it never branches on the kind of identity, and no role picks or raises its own rights: the receiving end of the
//! link stamps the identity (the host that implements [`LayerStore`](crate::LayerStore) brings its install identity by implementing
//! this trait; this crate mints none).

use fs_kernel_interfaces::module::{Context, Refusal};
use fs_kernel_interfaces::object::refuse_profile_write;

/// Pattern: Strategy (Capability) – asks a writer identity for its right to change one layer of a workflow record.
pub trait WriterRole {
    /// Whether this identity may replace the SHIPPED layer (the importer, the package install).
    ///
    /// # Errors
    /// `forbidden` when it may not.
    #[allow(clippy::result_large_err)] // `Refusal` is the kernel's refusal value, as everywhere in the contract
    fn may_refresh_shipped(&self) -> Result<(), Refusal>;

    /// Whether this identity may write the OWN layer (a person's edit; an install identity never may).
    ///
    /// # Errors
    /// `forbidden` when it may not.
    #[allow(clippy::result_large_err)] // as above
    fn may_write_own(&self) -> Result<(), Refusal>;

    /// Whether this identity may write the key `freesynergy.net:for` (the program a workflow belongs to) into the SHIPPED layer: only
    /// the package host's install push may. A person, a run, a bot and an AI seat may not; no default, so a role never gets it unasked.
    ///
    /// # Errors
    /// `forbidden` when it may not.
    #[allow(clippy::result_large_err)] // as above
    fn may_bind_program(&self) -> Result<(), Refusal>;
}

/// The link identity as a writer: a PERSON may do both (as before), everything else (a run, a bot, an AI seat) neither.
impl WriterRole for Context {
    fn may_refresh_shipped(&self) -> Result<(), Refusal> {
        refuse_profile_write(self)
    }

    fn may_write_own(&self) -> Result<(), Refusal> {
        refuse_profile_write(self)
    }

    fn may_bind_program(&self) -> Result<(), Refusal> {
        Err(Refusal::saying(
            &fs_kernel_interfaces::module::kinds::FORBIDDEN,
            FOR_REFUSED,
        ))
    }
}

/// The refusal text of a `for` from anyone but the package host.
pub const FOR_REFUSED: &str = "the key freesynergy.net:for binds a workflow to a program; only the package host's install push may write it";
