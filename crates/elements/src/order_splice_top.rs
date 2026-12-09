//! A top context put in on its own (`docs/plans/splice-d-stacked.md`,
//! section 4, "Insert"): a run of one new slot whose stacking is a top
//! context (`Stacking::top_context`) goes, with its subtree, at the end
//! of the kept steps, as the root context's highest layer. Any other
//! stacked run is left to `in_flow_subtrees`, which declines it.

use super::{Declined, Edit, Kept, Place, in_flow_subtrees};
use crate::layout::{Key, LayoutBox};
use crate::paint_order::{Stackings, Step};

/// A top context's splice: its one edit, its slots each with its clip
/// parent, and its slot with its z-index for `KeptOrder::top`.
pub(super) struct PutIn {
    pub(super) edit: Edit,
    pub(super) added: Vec<(usize, usize)>,
    pub(super) layer: (usize, i32),
}

/// The splice of `run`, new slots under `owner`, when it is one top
/// context; `None` when it is not one, and `Declined` when it is one but
/// a condition fails: its containing block is not `owner`, the path
/// above is not clear (`order_splice_path.rs`), a layer of the root
/// context not `freed` has a z-index as high, or a box below it is
/// stacked or already placed.
pub(super) fn put_in(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    (owner, run): (usize, &[usize]),
    (kept, freed): (&Kept<'_>, &[(usize, Key)]),
    place: Place<'_>,
) -> Result<Option<PutIn>, Declined> {
    let &[slot] = run else { return Ok(None) };
    let stacking = stackings.get(slot);
    let Some(z) = stacking.z.filter(|_| stacking.top_context()) else {
        return Ok(None);
    };
    let held_by_owner = boxes[owner].hoisted.contains(&slot);
    let clear = crate::order_splice_path::clear(boxes, stackings, kept.up, owner);
    if !held_by_owner || !clear || highest(kept.top, freed) >= Some(z) {
        return Err(Declined::InsertedStacked);
    }
    let below = in_flow_subtrees(boxes, stackings, slot, &boxes[slot].children)?;
    let slots: Vec<usize> = std::iter::once(slot)
        .chain(below.iter().map(|&(s, _)| s))
        .collect();
    if slots.iter().any(|&s| place(Step::Box(s)).is_some()) {
        return Err(Declined::InsertedHasPlace);
    }
    let steps = slots.iter().map(|&s| Step::Box(s));
    let inserted = steps
        .chain(slots.iter().map(|&s| Step::Outline(s)))
        .collect();
    Ok(Some(PutIn {
        edit: Edit {
            at: kept.order.len(),
            removed: 0,
            inserted,
        },
        added: std::iter::once((slot, owner)).chain(below).collect(),
        layer: (slot, z),
    }))
}

/// The highest z-index of the kept `top` layers that are not `freed`.
fn highest(top: &[(usize, i32)], freed: &[(usize, Key)]) -> Option<i32> {
    let kept = |&&(slot, _): &&(usize, i32)| !freed.iter().any(|&(gone, _)| gone == slot);
    top.iter().filter(kept).map(|&(_, z)| z).max()
}
