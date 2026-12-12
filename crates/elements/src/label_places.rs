//! The places of many labels in the kept order at once (`order_splice.rs` `removals`): the freed
//! slots' steps, one binary search each, were 27000 searches on a click-filter hide; sorted, they
//! are found in one forward pass that gallops from the last place found.

use crate::paint_labels::Label;

/// The position in `labels` (strictly increasing) of each of `wanted` (strictly increasing), in
/// order; a panic naming the label when `labels` holds none like it: the drawing steps label only
/// steps of this order (`KeptOrder::position_of`).
pub(crate) fn positions_of_sorted(labels: &[Label], wanted: &[Label]) -> Vec<usize> {
    let mut from = 0;
    wanted
        .iter()
        .map(|&label| {
            let at = gallop(&labels[from..], label).map(|found| from + found);
            let at = at.unwrap_or_else(|| {
                panic!(
                    "label {label} names no step of the kept paint order: the drawing steps were \
                     labelled from another order (paint_partial.rs); reproduce with `cargo xtask test`"
                )
            });
            from = at;
            at
        })
        .collect()
}

/// The position of `label` in `labels`, found by doubling a step from the start then searching the
/// last interval: O(log of the distance), not of the length.
fn gallop(labels: &[Label], label: Label) -> Option<usize> {
    let mut step = 1;
    while step < labels.len() && labels[step] < label {
        step *= 2;
    }
    let (low, high) = (step / 2, (step + 1).min(labels.len()));
    labels[low..high]
        .binary_search(&label)
        .ok()
        .map(|found| low + found)
}

#[cfg(test)]
#[path = "label_places_tests.rs"]
mod tests;
