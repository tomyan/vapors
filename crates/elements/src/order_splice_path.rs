//! Whether a stacked box under `owner` can be spliced in or out whole
//! (`docs/plans/splice-d-stacked.md`, section 4, condition 4): from the
//! owner up to the root, each box is its parent's child, none roots a
//! stacking context and none scrolls. Then the stacked box's enclosing
//! context is the root, and no scroll container's thumb was moved after
//! its steps (`thumb_order.rs`).

use crate::layout::LayoutBox;
use crate::paint_order::Stackings;
use crate::placement::NO_SLOT;
use crate::slot_list::SlotList;

/// Whether the path from `owner` to the root is clear. `up` is each
/// slot's placement container: the parent of an in-flow box, the
/// containing block of an out-of-flow one, which is checked to be the
/// parent, since the boxes between are not read.
pub(crate) fn clear(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    up: &SlotList<usize>,
    owner: usize,
) -> bool {
    let mut at = owner;
    loop {
        let stacking = stackings.get(at);
        if stacking.scrolls || (at != 0 && stacking.roots_context()) {
            return false;
        }
        if at == 0 {
            return true;
        }
        let parent = up[at];
        if parent == NO_SLOT || !boxes[parent].children.contains(&at) {
            return false;
        }
        at = parent;
    }
}
