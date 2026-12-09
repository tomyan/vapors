//! Boxes positioned with `z-index: auto` put in or taken out
//! (`order_splice.rs`), as gui-bench's chart bars are, under any number
//! of reshaped slots in one update.
//!
//! Such a box R is a layer of its enclosing stacking context and roots
//! none (`Stacking::auto_layer`). It paints whole, as one run: its box,
//! its in-flow descendants' boxes, then their outlines in its own frame
//! (`paint_order.rs`, `Walk::layer`). The context paints its layers with
//! `z-index` auto or 0 in tree order, each run after the last. So when R's
//! parent has a kept child N after R that is such a layer (positioned,
//! `z-index` auto or 0), with only boxes put in between, N is the next
//! layer after R in tree order, and R's run goes just before N's first
//! step, its box. A scroll container holding R holds N too, and its thumb,
//! moved after the last of its descendants' steps (`thumb_order.rs`),
//! stays after N's.
//!
//! A positioned box P below R with `z-index: auto` is a layer of the
//! same context (`paint_order.rs`, `collect`), with a run of its own: R's
//! subtree is contiguous in tree order, so P's run comes after R's and
//! before N's, and R's positioned descendants' runs follow R's in tree
//! order. Anything else declines (`SpliceDecline`): an unanchored R, an
//! absolute R or P held by a box other than its parent, or a box below R
//! that roots a context, is fixed or scrolls.
//!
//! A freed layer's steps are taken out by place, as every freed slot's
//! are, unless a kept thumb follows one of the freed steps: that thumb may
//! have been placed after it, and its place after the removal is not read.

use std::ops::Range;

use super::{Children, Declined, Edit, Place, placed};
use crate::changed_slots::ChangedSlots;
use crate::layout::LayoutBox;
use crate::paint_order::{Stacking, Stackings, Step};

/// `run`, a range of `new`, cut into its parts of in-flow and of
/// positioned slots, in order; true marks a positioned part.
pub(super) fn parts(
    stackings: &Stackings,
    new: &[usize],
    run: Range<usize>,
) -> Vec<(Range<usize>, bool)> {
    let mut parts: Vec<(Range<usize>, bool)> = Vec::new();
    for at in run {
        let positioned = stackings.get(new[at]).positioned;
        match parts.last_mut() {
            Some((part, kind)) if *kind == positioned && part.end == at => part.end = at + 1,
            _ => parts.push((at..at + 1, positioned)),
        }
    }
    parts
}

/// The edit putting `part`, positioned slots of `children.new`, in before
/// the next kept layer sibling; each slot and its subtree added under
/// their parents.
pub(super) fn put_in(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    children: &Children<'_>,
    part: Range<usize>,
    place: Place<'_>,
    added: &mut Vec<(usize, usize)>,
) -> Result<Edit, Declined> {
    let mut inserted = Vec::new();
    for &slot in &children.new[part.clone()] {
        for run in layer(boxes, stackings, children.owner, slot)? {
            if run.iter().any(|&(s, _)| place(Step::Box(s)).is_some()) {
                return Err(Declined::InsertedHasPlace);
            }
            inserted.extend(run.iter().map(|&(s, _)| Step::Box(s)));
            inserted.extend(run.iter().map(|&(s, _)| Step::Outline(s)));
            added.extend(run);
        }
    }
    let next = children.next_layer(stackings, part.end)?;
    Ok(Edit {
        at: placed(place, Step::Box(next)),
        removed: 0,
        inserted,
    })
}

/// The runs of `slot`, a new child of `owner`, in paint order: `slot`
/// and its in-flow descendants, then each positioned descendant's own
/// run in tree order; each box with its parent. `Declined` unless every
/// positioned box among them is an auto layer its parent holds.
fn layer(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    owner: usize,
    slot: usize,
) -> Result<Vec<Vec<(usize, usize)>>, Declined> {
    let mut runs = Vec::new();
    run(boxes, stackings, (slot, owner), &mut runs)?;
    Ok(runs)
}

/// `slot`'s run pushed onto `runs`, then its positioned descendants'.
fn run(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    (slot, parent): (usize, usize),
    runs: &mut Vec<Vec<(usize, usize)>>,
) -> Result<(), Declined> {
    held_layer(boxes, stackings, (slot, parent))?;
    let mut flow = vec![(slot, parent)];
    let mut nested = Vec::new();
    let mut open = below(boxes, slot);
    while let Some((s, p)) = open.pop() {
        if stackings.get(s) == Stacking::default() {
            flow.push((s, p));
            open.extend(below(boxes, s));
        } else {
            nested.push((s, p));
        }
    }
    runs.push(flow);
    nested
        .into_iter()
        .try_for_each(|layer| run(boxes, stackings, layer, runs))
}

/// `Declined` unless `slot` is an auto layer `parent` holds.
fn held_layer(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    (slot, parent): (usize, usize),
) -> Result<(), Declined> {
    let stacking = stackings.get(slot);
    if !stacking.auto_layer() {
        return Err(Declined::InsertedStacked);
    }
    // an absolute box's clip parent is its containing block, which the
    // splice puts it under; it is read as the parent only when it is
    if stacking.out_of_flow() && !boxes[parent].hoisted.contains(&slot) {
        return Err(Declined::LayerNotHeld);
    }
    Ok(())
}

/// `slot`'s children, each with it, last first, for a stack popping
/// them in tree order.
fn below(boxes: &[LayoutBox], slot: usize) -> Vec<(usize, usize)> {
    boxes[slot]
        .children
        .iter()
        .rev()
        .map(|&child| (child, slot))
        .collect()
}

impl Children<'_> {
    /// The first kept child at or after `from`, when it is a layer of
    /// the same group (positioned, `z-index` auto or 0); `Declined` when
    /// the first kept child is not, or none is: the children skipped are
    /// new, and each new one is put in or declined on its own.
    fn next_layer(&self, stackings: &Stackings, from: usize) -> Result<usize, Declined> {
        let next = (from..self.new.len()).find(|&at| self.kept_at(at));
        let Some(slot) = next.map(|at| self.new[at]) else {
            return Err(Declined::LayerUnanchored);
        };
        let stacking = stackings.get(slot);
        if stacking.positioned && matches!(stacking.z, None | Some(0)) {
            return Ok(slot);
        }
        Err(Declined::LayerUnanchored)
    }
}

/// `Declined` when a layer was freed and a kept thumb follows a freed
/// step in `order`: the thumb may have been placed after it.
pub(super) fn check_freed(
    changed: &ChangedSlots,
    order: &[Step],
    place: Place<'_>,
) -> Result<(), Declined> {
    if changed.stackings.freed_layers.is_empty() {
        return Ok(());
    }
    let steps = changed
        .freed
        .iter()
        .flat_map(|&(slot, _)| [Step::Box(slot), Step::Outline(slot)]);
    for step in steps {
        if let Some(Step::Thumb(_)) = order.get(placed(place, step) + 1) {
            return Err(Declined::FreedBeforeThumb);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "order_splice_layers_tests.rs"]
mod tests;
