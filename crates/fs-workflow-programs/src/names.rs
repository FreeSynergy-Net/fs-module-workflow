//! The small typed values of the contract.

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

/// Who caused the install, kept beside the list: the person or AI actor of the job behind a run stamp, or the seat itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance(pub String);
