//! Slots named more than once, made once each. An update hands paint
//! lists that repeat a slot: a box built again is also among the slots
//! whose clips were redone, and a scroll container is painted again
//! and named again for its thumbs.

/// The `slots`, each once, where it is first named, in the order given;
/// `count` is the number of slots there are.
///
/// # Panics
///
/// When a slot is not below `count`.
pub(crate) fn once_each(
    slots: impl Iterator<Item = usize>,
    count: usize,
) -> impl Iterator<Item = usize> {
    let mut seen = vec![false; count];
    slots.filter(move |&slot| {
        let seen = seen.get_mut(slot).unwrap_or_else(|| {
            panic!(
                "slot {slot} is named among {count} slots: a list of changed slots holds one \
                 the boxes do not (once_each.rs); reproduce with `cargo xtask test`"
            )
        });
        !std::mem::replace(seen, true)
    })
}

#[cfg(test)]
#[path = "once_each_tests.rs"]
mod tests;
