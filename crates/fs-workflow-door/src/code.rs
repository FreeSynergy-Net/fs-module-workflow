//! The code of a refusal of the door, as a word a component can build a text name from.
//!
//! Pattern: Adapter – the door says `forbidden` with a detail (`no-profile`, `unknown-run`, ...) or `loop`; the client port keeps the
//! reasons of `data/own-reasons.txt` and `too-deep` as their own words and says `forbidden` for every other refusal of the door.
//! Anything else (a refusal of a step) keeps the key of its kind. The words are the module's; nothing here makes a sentence.

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_types::{CheckedName, CommandWord};
use fs_workflow_client::RunReport;

const OWN: &str = include_str!("../data/own-reasons.txt");

pub(crate) fn word(text: &str) -> CommandWord {
    CommandWord::parse(text).expect("a word")
}

/// The word of `refusal`.
///
/// # Panics
/// Never: the fallback words are constants.
#[must_use]
pub fn code_of(refusal: &Refusal) -> CommandWord {
    let kind = refusal.kind().key();
    if kind == "loop" {
        return word("too-deep");
    }
    if kind == "forbidden" {
        let own = OWN
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .any(|l| l == refusal.detail());
        return if own {
            word(refusal.detail())
        } else {
            word("forbidden")
        };
    }
    CommandWord::parse(refusal.detail()).unwrap_or_else(|_| word(kind))
}

pub(crate) fn refused(refusal: &Refusal) -> RunReport {
    RunReport::Refused {
        code: code_of(refusal),
        params: Vec::new(),
    }
}
