//! Pattern: Fake – the guard's consents as the fakes of the run stores see them: each is granted for exactly one start and used once.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};

use crate::{ConsentStart, RecordName};

/// The consents a fake store knows: name, what it was granted for, whether it is used up.
#[derive(Clone, Debug, Default)]
pub struct ConsentBook(Vec<(RecordName, ConsentStart, bool)>);

impl ConsentBook {
    /// Grants `consent` for exactly `start`.
    pub fn grant(&mut self, consent: &str, start: ConsentStart) {
        self.0.push((RecordName::of(consent), start, false));
    }

    /// Uses `consent` up for `start`: refused when it is unknown, was granted for another start, or is used already.
    ///
    /// # Errors
    /// `forbidden`: `consent-unknown`, `consent-other-start` or `consent-used`.
    pub fn use_up(&mut self, consent: &RecordName, start: &ConsentStart) -> Result<(), Refusal> {
        let refuse = |detail| Refusal::saying(&kinds::FORBIDDEN, detail);
        let (_, granted, used) = self
            .0
            .iter_mut()
            .find(|(name, _, _)| name == consent)
            .ok_or_else(|| refuse("consent-unknown"))?;
        if granted != start {
            return Err(refuse("consent-other-start"));
        }
        if *used {
            return Err(refuse("consent-used"));
        }
        *used = true;
        Ok(())
    }
}
