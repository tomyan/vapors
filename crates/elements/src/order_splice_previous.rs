//! Where positioned boxes put in go when no kept layer sibling follows
//! them (`order_splice_layers.rs`, `next_layer`): just after the layer
//! before them in tree order, when that layer is found within their
//! parent and ends at a known step.
//!
//! The context paints its layers with `z-index` auto or 0 in tree order,
//! each whole, as one run (`paint_order.rs`). A layer A whose subtree
//! holds no box with a stacking other than the default paints exactly
//! its frame: its box, its in-flow descendants' boxes, then their
//! outlines in tree order, so its run ends with the outline of the last
//! in-flow box of its subtree (`Walk::layer`, `Walk::whole`). Walking
//! back over the parent's kept children before the new box R, each must
//! hold nothing stacked, an in-flow one in itself and below, until the
//! first positioned one: when it is such an A, R's runs go just after
//! it. When none is positioned, the parent itself is A if it is an auto
//! layer or roots a context (the root box does): R is then the first
//! layer of its subtree, painted just after the parent's frame. Anything
//! else declines (`LayerUnanchored`).
//!
//! A scroll container's thumb is moved after the last box inside it
//! that paints later (`thumb_order.rs`), always just after a box step.
//! One holding R whose thumb lies before R's place, inside A's run,
//! would follow R's last box in a fresh walk. Every kept thumb inside
//! A's run is noted, and the splice puts each back after the last box
//! inside its scroller (`kept_order_thumbs.rs`).

use rustc_hash::FxHashSet;

use super::{Children, Declined, Kept, Place, flow_and_stacked, placed};
use crate::layout::LayoutBox;
use crate::paint_order::{Stacking, Stackings, Step};

/// Which condition declined the place after a previous layer, for the
/// unit tests that tell the conditions apart: each is reported as
/// `LayerUnanchored`, which is public, and the reasons are not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unanchored {
    /// A kept sibling before R, or a box below it, is stacked.
    StackedBefore,
    /// No positioned kept sibling before R, and the parent is neither an
    /// auto layer nor a context's root: in flow, or a positioned scroll
    /// container with `z-index: auto`, whose thumb would move.
    InFlowParent,
}

#[cfg(test)]
thread_local! {
    /// The condition the last decline on this thread named.
    pub(crate) static LAST_UNANCHORED: std::cell::Cell<Option<Unanchored>> =
        const { std::cell::Cell::new(None) };
}

/// `LayerUnanchored`, noting `why` for the unit tests.
fn unanchored(why: Unanchored) -> Declined {
    #[cfg(test)]
    LAST_UNANCHORED.with(|last| last.set(Some(why)));
    #[cfg(not(test))]
    let _ = why;
    Declined::LayerUnanchored
}

impl Children<'_> {
    /// The place just after the layer before `start` among the owner's
    /// children (see the module doc), each kept thumb in its run noted in
    /// `thumbs`; `LayerUnanchored` when it is not found within the owner.
    pub(super) fn after_previous_layer(
        &self,
        (boxes, stackings): (&[LayoutBox], &Stackings),
        (kept, place, thumbs): (&Kept<'_>, Place<'_>, &mut Vec<(usize, Declined)>),
        start: usize,
    ) -> Result<usize, Declined> {
        let layer = self.previous_layer(boxes, stackings, start)?;
        let last = last_in_frame(boxes, stackings, layer, self.put_in);
        let from = placed(place, Step::Box(layer));
        let at = placed(place, Step::Outline(last)) + 1;
        let noted = thumbs_between(kept, place, (from, at));
        thumbs.extend(noted.map(|scroller| (scroller, Declined::LayerUnanchored)));
        Ok(at)
    }

    /// The layer R's runs follow: the nearest positioned kept child
    /// before `start`, or the owner; each kept child walked back over
    /// holds nothing stacked.
    fn previous_layer(
        &self,
        boxes: &[LayoutBox],
        stackings: &Stackings,
        start: usize,
    ) -> Result<usize, Declined> {
        for at in (0..start).rev().filter(|&at| self.kept_at(at)) {
            let slot = self.new[at];
            let stacking = stackings.get(slot);
            let plain = if stacking.positioned {
                stacking.auto_layer()
            } else {
                stacking == Stacking::default()
            };
            if !plain || stacked_below(boxes, stackings, slot) {
                return Err(unanchored(Unanchored::StackedBefore));
            }
            if stacking.positioned {
                return Ok(slot);
            }
        }
        let owner = stackings.get(self.owner);
        if self.owner == 0 || owner.auto_layer() || owner.roots_context() {
            return Ok(self.owner);
        }
        Err(unanchored(Unanchored::InFlowParent))
    }
}

/// Whether a box below `slot` has a stacking other than the default.
fn stacked_below(boxes: &[LayoutBox], stackings: &Stackings, slot: usize) -> bool {
    let below = (slot, boxes[slot].children.as_slice());
    let stacked = flow_and_stacked(boxes, stackings, below, (&mut Vec::new(), &mut Vec::new()));
    !stacked.is_empty()
}

/// The last box of `layer`'s frame in the kept order: the last of it and
/// its in-flow descendants in tree order, not counting those `put_in`
/// this update, which have no place yet.
fn last_in_frame(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    layer: usize,
    put_in: &FxHashSet<usize>,
) -> usize {
    let in_frame = |child: &&usize| !put_in.contains(*child) && !stackings.get(**child).positioned;
    let mut last = layer;
    while let Some(&child) = boxes[last].children.iter().rev().find(in_frame) {
        last = child;
    }
    last
}

/// The scroll containers whose kept thumb lies strictly between places
/// `from` and `to`: read from the steps between or from the thumbs,
/// whichever are fewer.
fn thumbs_between(
    kept: &Kept<'_>,
    place: Place<'_>,
    (from, to): (usize, usize),
) -> impl Iterator<Item = usize> {
    let steps = (from + 1)..to;
    let found: Vec<usize> = if steps.len() <= kept.thumbs.len() {
        let thumb = |step: &Step| matches!(step, Step::Thumb(_)).then(|| step.index());
        kept.order[steps].iter().filter_map(thumb).collect()
    } else {
        let inside = |thumb: &&usize| steps.contains(&placed(place, Step::Thumb(**thumb)));
        kept.thumbs.iter().filter(inside).copied().collect()
    };
    found.into_iter()
}

#[cfg(test)]
#[path = "order_splice_previous_tests.rs"]
mod tests;
