//! The `rects` and `paddings` maps of a paint (each element's border
//! box and padding box's top-left), kept from the last paint and
//! patched only for the slots this update changed (IU3 3c-3b,
//! `docs/plans/iu3.md`): a rebuilt or moved element's entries replaced,
//! a freed one's removed. The rects of a text run's inline elements are
//! its part's entries, put and removed with it (`kept_box.rs`). Each
//! element's entries are in its scroll frame (`frames.rs`), noted in
//! `node_frames` beside them. A debug
//! build compares the maps with maps built afresh
//! (`kept_paint_check.rs`).

use crate::changed_slots::ChangedSlots;
use crate::kept_order::KeptOrder;
use crate::layout::{BoxRect, Content, Key, LayoutBox};
use crate::painted::Painted;

/// Fills `painted`'s maps: its `kept` maps patched for `changed`, or
/// built from every box when nothing is kept. Notes how many elements'
/// entries were replaced or removed.
pub(crate) fn fill(painted: &mut Painted, placed: Placed<'_>, kept: bool, changed: &ChangedSlots) {
    painted.maps_patched = if kept {
        patch(painted, placed, changed)
    } else {
        build(painted, placed)
    };
}

/// The boxes, their rects and the kept order, which holds each one's
/// scroll frame.
pub(crate) type Placed<'a> = (&'a [LayoutBox], &'a [BoxRect], &'a KeptOrder);

/// Puts every element's entries into `painted`'s maps; how many.
pub(crate) fn build(painted: &mut Painted, placed: Placed<'_>) -> usize {
    let put = |slot: &usize| put(painted, placed, *slot);
    (0..placed.0.len()).filter(put).count()
}

/// Removes the freed elements' entries, then puts the rebuilt and moved
/// elements' entries, and those whose clips were redone; how many
/// elements. Removing first lets a node freed and built again in one
/// update keep its new entries. A box that starts or stops scrolling,
/// or changes containing block, is restyled, which builds its subtree
/// again; a lane whose framing flips moves its children's subtrees to
/// other frames with no box built or moved, which the clips redone
/// under them (`KeptOrder::redone`) name.
fn patch(painted: &mut Painted, placed: Placed<'_>, changed: &ChangedSlots) -> usize {
    let removed = changed
        .freed
        .iter()
        .filter(|(_, key)| remove(painted, *key))
        .count();
    let slots = patched_slots(changed, &placed.2.redone, placed.0.len());
    let put = slots.into_iter().filter(|&slot| put(painted, placed, slot));
    removed + put.count()
}

/// The rebuilt and moved slots and those whose clips were `redone`,
/// each once, of `count` slots. Their order is the order they are
/// named in: each one's entries go into maps, which keep no order. A
/// show of 750 rows names 27,004, every slot twice (rebuilt and
/// redone), and they were sorted to drop the repeats.
fn patched_slots(changed: &ChangedSlots, redone: &[usize], count: usize) -> Vec<usize> {
    // Why all three lists are joined. Where the order was kept and its
    // clips redone (`KeptOrder::reclipped`, and a splice, which calls
    // it), every rebuilt and moved slot is a start of `Clips::redo_under`
    // and so is among the redone: there the first two lists add nothing.
    // Where the order was walked afresh after a splice was declined
    // (`KeptOrder::of`), the redone are what the walk from slot 0
    // reached, and that every rebuilt and moved slot is among them holds
    // in every test of this crate but is not shown from the clip tree.
    // So the rebuilt and moved lists stay; no test fails with the moved
    // list left out.
    let all = changed.rebuilt.iter().chain(&changed.moved).chain(redone);
    crate::once_each::once_each(all.copied(), count).collect()
}

/// Removes an element's entries; whether `key` is an element's.
fn remove(painted: &mut Painted, key: Key) -> bool {
    let Key::Element(node) = key else {
        return false;
    };
    painted.rects.remove(&node);
    painted.paddings.remove(&node);
    painted.node_frames.remove(&node);
    true
}

/// Puts the entries of the element at `slot`; whether it holds one.
fn put(painted: &mut Painted, (boxes, rects, order): Placed<'_>, slot: usize) -> bool {
    let Content::Element(node) = boxes[slot].content else {
        return false;
    };
    painted.rects.insert(node, rects[slot]);
    painted.node_frames.insert(node, order.clips.frame(slot));
    let padding = crate::clip::padding_box(&boxes[slot], rects[slot]);
    painted.paddings.insert(node, [padding.x, padding.y]);
    true
}
