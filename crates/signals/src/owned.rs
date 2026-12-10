//! What an owner holds of its child owners and nodes, and the count of
//! entries scanned to remove one, which the scaling tests read.

use std::cell::Cell;

thread_local! {
    static SCANNED: Cell<u64> = const { Cell::new(0) };
}

/// Adds `entries` to the entries scanned on this thread.
pub(crate) fn note_scanned(entries: usize) {
    SCANNED.with(|scanned| scanned.set(scanned.get() + entries as u64));
}

/// The entries of owners' lists of child owners and nodes scanned on
/// this thread so far, to remove disposed ones. For tests that pin how
/// disposal scales (`tests/owner_dispose.rs`).
#[doc(hidden)]
#[must_use]
pub fn owner_entries_scanned() -> u64 {
    SCANNED.with(Cell::get)
}
