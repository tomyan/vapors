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
//! stays after N's. Anything else declines (`SpliceDecline`): an
//! unanchored R, an absolute R held by another containing block, or a
//! positioned box below R, which would be a layer of its own.
//!
//! A freed layer's steps are taken out by place, as every freed slot's
//! are, unless a kept thumb follows one of the freed steps: that thumb may
//! have been placed after it, and its place after the removal is not read.

use std::ops::Range;

use rustc_hash::FxHashMap;

use super::{Children, Declined, Edit, Place, in_flow_subtrees, placed};
use crate::changed_slots::ChangedSlots;
use crate::layout::LayoutBox;
use crate::paint_order::{Stackings, Step};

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
        let below = layer(boxes, stackings, children.owner, slot)?;
        if below.iter().any(|&(s, _)| place(Step::Box(s)).is_some()) {
            return Err(Declined::InsertedHasPlace);
        }
        inserted.extend(below.iter().map(|&(s, _)| Step::Box(s)));
        inserted.extend(below.iter().map(|&(s, _)| Step::Outline(s)));
        added.extend(below);
    }
    let next = children.next_layer(stackings, part.end)?;
    Ok(Edit {
        at: placed(place, Step::Box(next)),
        removed: 0,
        inserted,
    })
}

/// `slot`, a new child of `owner`, and the boxes below it in tree order,
/// each with its parent, when `slot` is an auto layer `owner` holds and
/// every box below it has the default stacking.
fn layer(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    owner: usize,
    slot: usize,
) -> Result<Vec<(usize, usize)>, Declined> {
    let stacking = stackings.get(slot);
    if !stacking.auto_layer() {
        return Err(Declined::InsertedStacked);
    }
    // an absolute box's clip parent is its containing block, which the
    // splice puts it under; it is read as the owner only when it is
    if stacking.out_of_flow() && !boxes[owner].hoisted.contains(&slot) {
        return Err(Declined::LayerNotHeld);
    }
    let below = in_flow_subtrees(boxes, stackings, slot, &boxes[slot].children)?;
    Ok(std::iter::once((slot, owner)).chain(below).collect())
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

/// The places the reshaped slots put steps in at, each with its slot.
#[derive(Default)]
pub(super) struct Places(FxHashMap<usize, usize>);

impl Places {
    /// Claims each place `edits` put steps in at for `owner`;
    /// `Declined` when another owner's edits put steps in there.
    pub(super) fn claim(&mut self, owner: usize, edits: &[Edit]) -> Result<(), Declined> {
        for edit in edits.iter().filter(|edit| !edit.inserted.is_empty()) {
            if *self.0.entry(edit.at).or_insert(owner) != owner {
                return Err(Declined::OwnersShareAPlace);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "order_splice_layers_tests.rs"]
mod tests;
