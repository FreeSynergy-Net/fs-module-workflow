//! The opaque handle of a run, and the book a door keeps its runs in.
//!
//! Pattern: Registry + Capability – a caller holds only a [`RunHandle`]; what the run may do (permit, depth) is looked up in the DOOR's
//! [`HandleBook`], never carried by the caller. A handle can only come out of a book, and only the book that issued it knows it, so a
//! hand-built or foreign handle gains nothing (the door refuses it).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Permit, RunLink};

static BOOKS: AtomicU64 = AtomicU64::new(1);

/// The handle of one run. No public constructor: it comes from [`HandleBook::issue`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunHandle {
    book: u64,
    serial: usize,
}

/// The runs one door has made.
#[derive(Debug)]
pub struct HandleBook {
    id: u64,
    runs: Mutex<Vec<(Permit, u32)>>,
}

impl Default for HandleBook {
    fn default() -> Self {
        Self::new()
    }
}

impl HandleBook {
    /// An empty book (every book has its own identity).
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: BOOKS.fetch_add(1, Ordering::Relaxed),
            runs: Mutex::new(Vec::new()),
        }
    }

    /// Make a run of `permit` at `depth`: the link carries the handle.
    ///
    /// # Panics
    /// When another thread panicked while holding the book (a poisoned lock).
    #[must_use]
    pub fn issue(&self, permit: Permit, depth: u32) -> RunLink {
        let mut runs = self.runs.lock().expect("the book is not poisoned");
        runs.push((permit.clone(), depth));
        let handle = RunHandle {
            book: self.id,
            serial: runs.len() - 1,
        };
        RunLink::minted(handle, permit, depth)
    }

    /// The permit and depth of the run `handle` names, if THIS book issued it.
    ///
    /// # Panics
    /// When another thread panicked while holding the book (a poisoned lock).
    #[must_use]
    pub fn lookup(&self, handle: &RunHandle) -> Option<(Permit, u32)> {
        if handle.book != self.id {
            return None;
        }
        let runs = self.runs.lock().expect("the book is not poisoned");
        runs.get(handle.serial).cloned()
    }
}
