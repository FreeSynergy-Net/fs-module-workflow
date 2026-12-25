//! Pattern: Visitor-free Value Encoding – every typed part of a plan writes itself as tagged, length-prefixed bytes in one fixed order.
//!
//! The same part always gives the same bytes on every build, and two parts that differ in any way give different bytes (a text never runs
//! into the next one: each is written with its length). The bytes are what the digest of a workflow is made of (`fs-workflow-run`). Each
//! type writes ITSELF through [`Canonical`], so a new kind of a set that can grow cannot be forgotten: the new kind does not compile until
//! it writes itself. A writer for a type from ANOTHER crate that is open for new kinds marks the output unknown and the plan gets no digest. A change of any written
//! byte changes every digest, so the writer of the whole plan names its format first and raises it with any change.

use fs_kernel_decision::Answer;
use fs_kernel_types::CheckedName as _;

use crate::{Arg, ArgValue, Case, Compare, MetadataValue, Next, SetPart, SetValue, Test};

/// A plan that has no canonical bytes: it holds a part of a kind the format does not know. The digest is refused, so no run starts on it;
/// the bytes are never made from a fallback text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownKind;

impl std::fmt::Display for UnknownKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the plan holds a part of a kind the plan format does not know")
    }
}

impl std::error::Error for UnknownKind {}

/// A byte writer with the shapes the format needs; it remembers when a part of an unknown kind was met.
#[derive(Debug, Default)]
pub struct CanonicalOut {
    bytes: Vec<u8>,
    unknown: bool,
}

impl CanonicalOut {
    /// An empty writer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// One tag byte.
    pub fn tag(&mut self, tag: u8) {
        self.bytes.push(tag);
    }

    /// A text, with its length first.
    pub fn text(&mut self, text: &str) {
        self.bytes
            .extend_from_slice(&(text.len() as u64).to_be_bytes());
        self.bytes.extend_from_slice(text.as_bytes());
    }

    /// A count (of steps, cases, parts).
    pub fn count(&mut self, count: usize) {
        self.bytes.extend_from_slice(&(count as u64).to_be_bytes());
    }

    /// A whole number.
    pub fn whole(&mut self, whole: i64) {
        self.bytes.extend_from_slice(&whole.to_be_bytes());
    }

    /// Marks the output: a part of a kind the format does not know was met, so there are no bytes.
    pub fn unknown(&mut self) {
        self.unknown = true;
    }

    /// The bytes, or [`UnknownKind`] when an unknown kind was met on the way.
    ///
    /// # Errors
    /// [`UnknownKind`] as said above.
    pub fn finish(self) -> Result<Vec<u8>, UnknownKind> {
        if self.unknown {
            Err(UnknownKind)
        } else {
            Ok(self.bytes)
        }
    }
}

/// A typed part of a plan that writes itself as canonical bytes.
pub trait Canonical {
    /// Writes this part, tagged and length-prefixed, in its one fixed order.
    fn write(&self, out: &mut CanonicalOut);
}

impl Canonical for MetadataValue {
    fn write(&self, out: &mut CanonicalOut) {
        match self {
            Self::Text(text) => {
                out.tag(1);
                out.text(text);
            }
            Self::Whole(whole) => {
                out.tag(2);
                out.whole(*whole);
            }
            Self::Flag(flag) => {
                out.tag(3);
                out.tag(u8::from(*flag));
            } // no other arm: the type lives in this crate, so a new kind of value does not compile until it is written above; the head
              // that adds one raises the format of the plan in the same go
        }
    }
}

impl Canonical for Arg {
    fn write(&self, out: &mut CanonicalOut) {
        out.text(self.path());
        // a literal and a reference that print the same must still differ; a new kind of value does not compile until it is written here
        match self.value() {
            ArgValue::Literal(text) => {
                out.tag(1);
                out.text(text);
            }
            // an input reference
            ArgValue::Input(_) => {
                out.tag(2);
                out.text(&self.shown());
            }
            // the typed result of an earlier step
            ArgValue::Context(_) => {
                out.tag(3);
                out.text(&self.shown());
            }
        }
    }
}

impl Canonical for Next {
    fn write(&self, out: &mut CanonicalOut) {
        match self {
            Self::Continue => out.tag(0),
            Self::Goto(step) => {
                out.tag(1);
                out.text(step.as_str());
            }
            Self::End => out.tag(2),
        }
    }
}

impl Canonical for Compare {
    fn write(&self, out: &mut CanonicalOut) {
        match self {
            Self::Equals(value) => {
                out.tag(1);
                value.write(out);
            }
            Self::NotEquals(value) => {
                out.tag(2);
                value.write(out);
            }
            Self::AtLeast(least) => {
                out.tag(3);
                out.whole(*least);
            }
        }
    }
}

impl Canonical for Test {
    fn write(&self, out: &mut CanonicalOut) {
        match self {
            Self::Answer { of, on } => {
                out.tag(1);
                out.text(of.as_str());
                out.tag(match on {
                    Answer::Yes => 1,
                    Answer::No => 2,
                    Answer::Open => 3,
                });
            }
            Self::Field {
                of,
                field,
                compare,
                default,
            } => {
                out.tag(2);
                out.text(of.as_str());
                out.text(field.as_str());
                compare.write(out);
                match default {
                    Some(value) => {
                        out.tag(1);
                        value.write(out);
                    }
                    None => out.tag(0),
                }
            }
            Self::And(parts) => {
                out.tag(3);
                out.count(parts.len());
                for part in parts {
                    part.write(out);
                }
            }
        }
    }
}

impl Canonical for Case {
    fn write(&self, out: &mut CanonicalOut) {
        self.test.write(out);
        self.then.write(out);
    }
}

impl Canonical for SetValue {
    fn write(&self, out: &mut CanonicalOut) {
        match self {
            Self::Literal(value) => {
                out.tag(1);
                value.write(out);
            }
            Self::Context(reference) => {
                out.tag(2);
                out.text(reference.step().as_str());
                out.text(reference.field().as_str());
            }
        }
    }
}

impl Canonical for SetPart {
    fn write(&self, out: &mut CanonicalOut) {
        out.text(self.field.as_str());
        self.value.write(out);
    }
}
