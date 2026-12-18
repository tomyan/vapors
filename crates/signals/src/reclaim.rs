//! Disposed owners' values, held for a later drop (DEC-B-RECLAIM).
//!
//! Off by default: `Owner::dispose` drops what it disposes before it
//! returns. An app that turns holding on ([`hold_disposed`]) has a
//! disposal that runs no cleanup and owns no task keep its values and
//! computes here, and drops them, oldest first and each in the order a
//! disposal drops them, when it calls [`reclaim`]. `ElementsApp` turns
//! it on and reclaims after each present, so a removed row's values are
//! dropped after the next present, not inside the input that removed
//! it. `on_cleanup` is unchanged: a disposal holding a cleanup or a task
//! is never held, so cleanups still run inside `dispose`, in the same
//! order. Use `on_cleanup` for anything that must be released promptly.
//!
//! One limit: a cleanup belonging to an owner reached only through a
//! held value runs when that value is dropped, after the present. That
//! needs a component that disposes its owner on drop (one not mounted
//! with `owned_by_parent()`) kept in a signal or an effect's closure;
//! generated code always mounts with `owned_by_parent()`, which is the
//! fix for hand-written code too.

use std::cell::RefCell;
use std::collections::VecDeque;

use crate::owner::Released;

thread_local! {
    /// `None` while holding is off; otherwise the held disposals, oldest
    /// first.
    static HELD: RefCell<Option<VecDeque<Released>>> = const { RefCell::new(None) };
}

/// Turns holding on or off for this thread. Turning it off drops what is
/// held, oldest first.
pub fn hold_disposed(on: bool) {
    let held = HELD.with(|held| {
        let mut held = held.borrow_mut();
        if on {
            held.get_or_insert_with(VecDeque::new);
            None
        } else {
            held.take()
        }
    });
    // dropped outside the borrow: a value's drop may dispose again
    finish_all(held.into_iter().flatten());
}

/// Drops up to `budget` held disposals, oldest first. True when some
/// are still held. One disposal is one `Owner::dispose` call with all
/// it owns, however many rows that holds.
#[must_use]
pub fn reclaim(budget: usize) -> bool {
    let taken: Vec<Released> = HELD.with(|held| {
        let mut held = held.borrow_mut();
        let Some(queue) = held.as_mut() else {
            return Vec::new();
        };
        let count = budget.min(queue.len());
        queue.drain(..count).collect()
    });
    finish_all(taken);
    held_count() > 0
}

/// The disposals held now, for tests and counters.
#[must_use]
pub fn held_count() -> usize {
    HELD.with(|held| held.borrow().as_ref().map_or(0, VecDeque::len))
}

/// Holds `released` when holding is on and it only drops; otherwise
/// gives it back to be finished now.
pub(crate) fn hold(released: Released) -> Option<Released> {
    if !released.only_drops() {
        return Some(released);
    }
    HELD.with(|held| match held.borrow_mut().as_mut() {
        Some(queue) => {
            queue.push_back(released);
            None
        }
        None => Some(released),
    })
}

fn finish_all(disposals: impl IntoIterator<Item = Released>) {
    for released in disposals {
        released.finish();
    }
}
