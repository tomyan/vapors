//! Where an inserted run's steps go in the kept order
//! (`order_splice.rs`): its box steps into its parent's flow run and
//! its outline steps into the enclosing frame's outlines, at the
//! matching place. The anchor is a kept in-flow sibling's step, found
//! through the slot-to-step index, or the last in-flow box of the
//! previous sibling's subtree, found by walking that subtree.

use std::ops::Range;

use rustc_hash::FxHashSet;

use super::{Children, Declined, Edit, Place, in_flow_subtrees, placed};
use crate::layout::LayoutBox;
use crate::paint_order::{Stackings, Step};

impl Children<'_> {
    /// The box and outline edits of `run`, in-flow slots of `new`,
    /// with their subtrees added under their parents.
    pub(super) fn flow_edits(
        &self,
        boxes: &[LayoutBox],
        stackings: &Stackings,
        run: Range<usize>,
        place: Place<'_>,
        added: &mut Vec<(usize, usize)>,
    ) -> Result<[Edit; 2], Declined> {
        let below = in_flow_subtrees(boxes, stackings, self.owner, &self.new[run.clone()])?;
        if below
            .iter()
            .any(|&(slot, _)| place(Step::Box(slot)).is_some())
        {
            return Err(Declined::InsertedHasPlace);
        }
        let (boxes_at, outlines_at) = self.anchors(boxes, stackings, &run, place)?;
        let steps =
            |step: fn(usize) -> Step| below.iter().map(move |&(slot, _)| step(slot)).collect();
        let edits = [
            Edit {
                at: boxes_at,
                removed: 0,
                inserted: steps(Step::Box),
            },
            Edit {
                at: outlines_at,
                removed: 0,
                inserted: steps(Step::Outline),
            },
        ];
        added.extend(below);
        Ok(edits)
    }

    /// Where `run`'s box steps and outline steps go: before the next
    /// kept in-flow sibling's, after the last in-flow box of the
    /// previous one's, or, when the owner keeps no children, after its
    /// own; `Declined` when it keeps only out-of-flow children, or the
    /// previous sibling holds a scroll container in flow.
    pub(super) fn anchors(
        &self,
        boxes: &[LayoutBox],
        stackings: &Stackings,
        run: &Range<usize>,
        place: Place<'_>,
    ) -> Result<(usize, usize), Declined> {
        let in_flow = |slot: &usize| !stackings.get(*slot).positioned;
        let mut after = (run.end..self.new.len())
            .filter(|&at| self.kept_at(at))
            .map(|at| &self.new[at]);
        if let Some(&next) = after.find(|slot| in_flow(slot)) {
            return Ok((
                placed(place, Step::Box(next)),
                placed(place, Step::Outline(next)),
            ));
        }
        let mut before = (0..run.start)
            .rev()
            .filter(|&at| self.kept_at(at))
            .map(|at| &self.new[at]);
        if let Some(&prev) = before.find(|slot| in_flow(slot)) {
            let last = last_in_flow(boxes, stackings, prev, self.put_in)?;
            return Ok((
                placed(place, Step::Box(last)) + 1,
                placed(place, Step::Outline(last)) + 1,
            ));
        }
        if self.keeps_any() {
            return Err(Declined::OnlyOutOfFlowKept);
        }
        let own = self.owner;
        Ok((
            placed(place, Step::Box(own)) + 1,
            placed(place, Step::Outline(own)) + 1,
        ))
    }
}

/// The last box painted in `root`'s flow, of the kept order: the last of
/// `root` and its in-flow descendants in tree order, not counting those
/// `put_in` this update (another reshaped slot's, whose edit then claims
/// the same place, `Places`); `Declined` when one scrolls, as its
/// thumb's place is not read.
fn last_in_flow(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    root: usize,
    put_in: &FxHashSet<usize>,
) -> Result<usize, Declined> {
    let (mut last, mut open) = (root, vec![root]);
    while let Some(slot) = open.pop() {
        let stacking = stackings.get(slot);
        if stacking.positioned {
            continue;
        }
        if stacking.scrolls {
            return Err(Declined::ScrollInPreviousSibling);
        }
        last = slot;
        let kept = |child: &&usize| !put_in.contains(*child);
        open.extend(boxes[slot].children.iter().rev().filter(kept));
    }
    Ok(last)
}
