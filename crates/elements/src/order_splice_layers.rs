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
//! With no such N, R's runs go after the layer before R within its
//! parent, when that layer's end is known (`order_splice_previous.rs`).
//!
//! A positioned box P below R with `z-index: auto` is a layer of the
//! same context (`paint_order.rs`, `collect`), with a run of its own: R's
//! subtree is contiguous in tree order, so P's run comes after R's and
//! before N's, and R's positioned descendants' runs follow R's in tree
//! order. Anything else declines (`SpliceDecline`): an R placed neither
//! before a next layer nor after a previous one, an absolute R or P held
//! by a box other than its parent, or a box below R that roots a
//! context, is fixed or scrolls.
//!
//! A freed layer's steps are taken out by place, as every freed slot's
//! are, unless a kept thumb follows one of the freed steps: that thumb may
//! have been placed after it, and its place after the removal is not read.

use std::ops::Range;

use super::{Children, Declined, Edit, Kept, Place, flow_and_stacked, placed};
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
/// the next kept layer sibling, or else after the layer before them
/// (`order_splice_previous.rs`); each slot and its subtree added under
/// their parents.
pub(super) fn put_in(
    (boxes, stackings): (&[LayoutBox], &Stackings),
    children: &Children<'_>,
    part: Range<usize>,
    (kept, place): (&Kept<'_>, Place<'_>),
    (added, thumbs): (&mut Vec<(usize, usize)>, &mut Vec<(usize, Declined)>),
) -> Result<Edit, Declined> {
    let mut inserted = Vec::new();
    // one walk's lists for every slot: a row put in is a layer, and its
    // runs listed apart were several lists for each row
    let mut walk = LayerWalk::default();
    for (row, &slot) in children.new[part.clone()].iter().enumerate() {
        walk.layer(boxes, stackings, children.owner, slot)?;
        if row == 0 {
            walk.reserve_rows((part.len(), boxes.len()), (&mut inserted, added));
        }
        for run in walk.runs() {
            if run.iter().any(|&(s, _)| place(Step::Box(s)).is_some()) {
                return Err(Declined::InsertedHasPlace);
            }
            inserted.extend(run.iter().map(|&(s, _)| Step::Box(s)));
            inserted.extend(run.iter().map(|&(s, _)| Step::Outline(s)));
            added.extend_from_slice(run);
        }
    }
    let at = match children.next_layer(stackings, part.end) {
        Some(next) => placed(place, Step::Box(next)),
        None => {
            let order = (kept, place, thumbs);
            children.after_previous_layer((boxes, stackings), order, part.start)?
        }
    };
    Ok(Edit {
        at,
        removed: 0,
        inserted,
    })
}

/// The runs of one new layer, each box with its parent, kept in lists
/// that the next layer's walk uses again.
#[derive(Default)]
struct LayerWalk {
    /// Every run's boxes, one run after another, in paint order.
    boxes: Vec<(usize, usize)>,
    /// Where each run ends in `boxes`.
    ends: Vec<usize>,
    /// The boxes a flow walk has still to visit; empty between walks.
    open: Vec<(usize, usize)>,
}

impl LayerWalk {
    /// Walks the runs of `slot`, a new child of `owner`, in paint order:
    /// `slot` and its in-flow descendants, then each positioned
    /// descendant's own run in tree order. `Declined` unless every box
    /// among them with a stacking other than the default is an auto
    /// layer its parent holds (a static box that scrolls declines too).
    fn layer(
        &mut self,
        boxes: &[LayoutBox],
        stackings: &Stackings,
        owner: usize,
        slot: usize,
    ) -> Result<(), Declined> {
        self.boxes.clear();
        self.ends.clear();
        self.run(boxes, stackings, (slot, owner))
    }

    /// `slot`'s run added, then its positioned descendants'.
    fn run(
        &mut self,
        boxes: &[LayoutBox],
        stackings: &Stackings,
        (slot, parent): (usize, usize),
    ) -> Result<(), Declined> {
        held_layer(boxes, stackings, (slot, parent))?;
        self.boxes.push((slot, parent));
        let below = (slot, boxes[slot].children.as_slice());
        let stacked = flow_and_stacked(boxes, stackings, below, (&mut self.open, &mut self.boxes));
        self.ends.push(self.boxes.len());
        (stacked.into_iter()).try_for_each(|layer| self.run(boxes, stackings, layer))
    }

    /// Room in `inserted` for two steps a box, and in `added` for each
    /// box, of `rows` layers the size of the one last walked, and at most
    /// `slots` boxes, as many as there are: rows put in together are
    /// usually alike, and the lists grew a row at a time before.
    fn reserve_rows(
        &self,
        (rows, slots): (usize, usize),
        (inserted, added): (&mut Vec<Step>, &mut Vec<(usize, usize)>),
    ) {
        let boxes = (self.boxes.len() * rows).min(slots);
        inserted.reserve(2 * boxes);
        added.reserve(boxes);
    }

    /// The runs of the layer last walked, in paint order.
    fn runs(&self) -> impl Iterator<Item = &[(usize, usize)]> {
        let starts = std::iter::once(0).chain(self.ends.iter().copied());
        starts
            .zip(&self.ends)
            .map(|(from, &to)| &self.boxes[from..to])
    }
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

impl Children<'_> {
    /// The first kept child at or after `from`, when it is a layer of
    /// the same group (positioned, `z-index` auto or 0); `None` when the
    /// first kept child is not, or none is: the children skipped are
    /// new, and each new one is put in or declined on its own.
    fn next_layer(&self, stackings: &Stackings, from: usize) -> Option<usize> {
        let next = (from..self.new.len()).find(|&at| self.kept_at(at))?;
        let slot = self.new[next];
        let stacking = stackings.get(slot);
        (stacking.positioned && matches!(stacking.z, None | Some(0))).then_some(slot)
    }
}

/// The scroll containers whose kept thumbs are in the run of thumbs
/// right after a freed step in `order` when a layer was freed, each with
/// the decline counted if its place is not known: those thumbs were
/// placed after the freed box, so the splice puts them back where a
/// walk puts them (`kept_order_thumbs.rs`).
pub(super) fn freed_thumbs(
    changed: &ChangedSlots,
    order: &[Step],
    place: Place<'_>,
) -> Vec<(usize, Declined)> {
    if changed.stackings.freed_layers.is_empty() {
        return Vec::new();
    }
    let steps = changed
        .freed
        .iter()
        .flat_map(|&(slot, _)| [Step::Box(slot), Step::Outline(slot)]);
    let after = |step| order[placed(place, step) + 1..].iter();
    let run = |step| {
        after(step).map_while(|step| match *step {
            Step::Thumb(scroller) => Some((scroller, Declined::FreedBeforeThumb)),
            Step::Box(_) | Step::Outline(_) => None,
        })
    };
    steps.flat_map(run).collect()
}

#[cfg(test)]
#[path = "order_splice_layers_tests.rs"]
mod tests;
