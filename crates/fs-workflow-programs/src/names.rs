//! The small typed values of the contract.
//!
//! Pattern: Value Object – small typed values (owner, generation, key, provenance) compared by value, never by identity.

/// The owner of a program: the kind of package (rpm, deb, own-files, ...) and the package id. The same id under two kinds is two owners.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Owner {
    pub kind: String,
    pub package: String,
}

/// The counter per package, raised by every job of the package host that touches the package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Generation(pub u64);

/// The counter of the package host's whole store, raised by every job and every sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TableGeneration(pub u64);

/// "Same attempt" of one job (128 bits); an identity, not a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StageKey(pub [u8; 16]);

/// The kind of actor that started the chain a push belongs to (as the door states it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A person.
    Person,
    /// An AI actor.
    Ai,
    /// A machine (a seat).
    Machine,
    /// A run (a chain that has its own origin recorded elsewhere).
    Run,
    /// A kind of actor this host does not know (the door grew one): kept as it is, never read as a known kind.
    Unknown,
}

/// Who caused the install, kept beside the list: the kind of the first actor of the chain, the seat it held, and the person who is
/// accountable (the principal). A typed value, never a text, so what reads it back reads fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    /// The kind of the first actor of the chain.
    pub origin: Origin,
    /// The seat that actor held, when it held one.
    pub seat: Option<String>,
    /// The person accountable, as the door's reference text.
    pub principal: String,
}
