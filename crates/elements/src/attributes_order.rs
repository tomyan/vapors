//! The order of attribute names: the one `Attributes` keeps its list in
//! and searches it by.

use std::cmp::Ordering;

/// How `held` orders against `name`: as `str::cmp` does, by bytes and
/// then by length. A loop of its own, not `str::cmp`: that calls libc's
/// memcmp, whose instruction count for one pair of names changes with
/// where the linker put a name's literal, so a hide or a show counted
/// more or fewer instructions for the same work.
pub(super) fn name_order(held: &str, name: &str) -> Ordering {
    for (ours, theirs) in std::iter::zip(held.bytes(), name.bytes()) {
        if ours != theirs {
            return ours.cmp(&theirs);
        }
    }
    held.len().cmp(&name.len())
}

#[cfg(test)]
#[path = "attributes_order_tests.rs"]
mod tests;
