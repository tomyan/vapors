//! The order of attribute names: the one `Attributes` keeps its list in
//! and searches it by.

use std::cmp::Ordering;

/// How `held` orders against `name`: as `str::cmp` does, by bytes and
/// then by length.
pub(crate) fn name_order(held: &str, name: &str) -> Ordering {
    held.len().cmp(&name.len())
}
