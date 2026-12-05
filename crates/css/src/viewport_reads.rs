//! Whether a piece of work read the viewport size: a `@media` size,
//! aspect-ratio or orientation feature evaluated against the viewport,
//! whatever it answered, or a `vw` or `vh` length resolved to px. The
//! elements crate keeps its styles across a window resize only while
//! none of them read it (docs/plans/resize-keeps-styles.md).
//!
//! The record is one flag per thread. The two readers
//! (`cascade/media_eval.rs`, `value/length.rs`) call [`note`]; a read
//! made outside any [`tracking_viewport_reads`] is reported to nobody.
//!
//! Relaxed guard: `Environment` and `Context` keep the viewport size
//! in public fields, so nothing stops a new reader from reading it
//! without [`note`]. Only the elements crate's debug comparison of
//! computed styles (`restyle_check.rs`) catches that, on a page a debug
//! run resizes; a release build keeps the stale style. Nothing catches
//! a used style that reads the size from the elements crate's
//! `Viewport` (`restyle_used.rs` reads its scale alone today).
//! Retired when the size can be read only through a recording
//! accessor: the two fields private, the copies from `Environment`
//! into `Context` and the media evaluator's sizes made without
//! recording, and the read recorded where a length or a feature uses
//! it. That changes public types, which entry 224 did not.

use std::cell::Cell;

thread_local! {
    /// Whether the innermost running scope has read the viewport size.
    static READ: Cell<bool> = const { Cell::new(false) };
}

/// Records a read of the viewport size.
pub(crate) fn note() {
    READ.set(true);
}

/// Runs `work` and reports whether it read the viewport size.
///
/// Scopes nest: a read inside an inner scope is also the outer
/// scope's, and a read the outer scope made before the inner one
/// started is not the inner's.
pub fn tracking_viewport_reads<T>(work: impl FnOnce() -> T) -> (T, bool) {
    let _scope = Scope::enter();
    let done = work();
    (done, READ.get())
}

/// One running scope: the enclosing scope's flag, put back with this
/// scope's reads added when it ends, by return or by unwinding.
struct Scope {
    outer: bool,
}

impl Scope {
    fn enter() -> Self {
        Self {
            outer: READ.replace(false),
        }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        READ.set(self.outer || READ.get());
    }
}
