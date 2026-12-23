//! Paint order, clip parents and scroll chains kept across updates,
//! spliced when the tree's shape changed by in-flow boxes inserted or
//! removed (`order_splice.rs`) and walked again over the whole tree
//! when it changed otherwise (`changed_slots.rs`); clips kept by slot
//! and redone under the changed slots (`kept_clips.rs`). IU3 3c-3c,
//! `docs/plans/iu3.md` "What is kept, and what redoes it". Every box
//! has an outline step, so an outline added or removed changes no
//! step. A debug build compares each part with one made afresh
//! (`kept_order_check.rs`).

use crate::changed_slots::ChangedSlots;
use crate::clip_tree::ClipTree;
use crate::kept_clips::{ClipInputs, Clips};
use crate::layout::{BoxRect, LayoutBox};
use crate::paint::PaintInput;
use crate::paint_labels::Label;
use crate::paint_order::{Step, paint_steps_and_top};
use crate::scroll_chains::Chains;
pub(crate) use labels::LabelOf;
#[cfg(test)]
thread_local! {
    /// How many full clip computations (`BoxClips::inner`) ran on this thread, for the tests that
    /// count them (`kept_clips_plain_tests.rs`).
    pub(crate) static FULL_CLIPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
pub(crate) use labels::POSITION_CALLS;
pub(crate) use walks::OrderWalks;

/// The steps of painting, where each box's clip comes from, each box's
/// clips, and the scroll chains.
#[derive(Debug, Default)]
pub(crate) struct KeptOrder {
    pub(crate) steps: Vec<Step>,
    /// Each step's label, increasing along `steps` (`paint_labels.rs`):
    /// what every reader of paint order compares.
    pub(crate) labels: Vec<Label>,
    /// The spacing of the last walk's labels, which an append or a
    /// prepend steps by.
    pub(crate) spacing: u64,
    /// The first and last labels of each run the last splice put in,
    /// which a run of the next leans on when it touches one
    /// (`paint_labels::Lean`).
    pub(crate) recent: Vec<(Label, Label)>,
    /// What the splice that made this did, for the drawing steps, the
    /// extents index and the hits to follow; empty unless it was spliced.
    pub(crate) splice_edits: crate::kept_order_splice::SpliceEdits,
    pub(crate) tree: ClipTree,
    pub(crate) clips: Clips,
    pub(crate) chains: Chains,
    /// The scroll containers, each with a thumb step.
    pub(crate) thumbs: Vec<usize>,
    /// The root context's layers with a positive z-index, each with it,
    /// in paint order: what a stacked insert is placed after
    /// (`order_splice_top.rs`, `docs/plans/splice-d-stacked.md`).
    pub(crate) top: Vec<(usize, i32)>,
    /// The slots whose clips the update that made this redid.
    pub(crate) redone: Vec<usize>,
    /// The slots a redo of clips has visited, empty between updates: kept
    /// so that a redo's cost follows the slots it visits (`slot_set.rs`).
    pub(crate) redo_done: crate::slot_set::SlotSet,
    /// What the update that made this walked, for `UpdateCounts`.
    pub(crate) walks: OrderWalks,
}

impl KeptOrder {
    /// The order of `boxes` at `rects`, every part made afresh.
    pub(crate) fn of(boxes: &[LayoutBox], rects: &[BoxRect], input: &PaintInput<'_>) -> Self {
        let tree = ClipTree::of(boxes);
        let (clips, redone) = Clips::of(
            &tree,
            &BoxClips {
                boxes,
                rects,
                input,
            },
        );
        let (steps, top) = paint_steps_and_top(boxes, &|index| input.stackings.get(index));
        Self {
            top,
            thumbs: thumbs(&steps),
            labels: crate::paint_labels::afresh(steps.len()),
            spacing: crate::paint_labels::spacing(steps.len()),
            recent: Vec::new(),
            splice_edits: crate::kept_order_splice::SpliceEdits::default(),
            steps,
            tree,
            clips,
            chains: Chains::of(boxes, &|index| input.stackings.scrolls(index)),
            walks: OrderWalks {
                order: 1,
                chains: 1,
                clips: redone.len(),
                ..OrderWalks::default()
            },
            redone,
            redo_done: crate::slot_set::SlotSet::default(),
        }
    }

    /// `last` kept for this update when the shape did not change, its
    /// clips redone under the `changed` slots; spliced when it changed
    /// by in-flow boxes inserted or removed, `label_of` giving each kept
    /// step's label; else made afresh.
    pub(crate) fn updated(
        last: Option<Self>,
        (boxes, rects): (&[LayoutBox], &[BoxRect]),
        input: &PaintInput<'_>,
        changed: &ChangedSlots,
        label_of: LabelOf<'_>,
    ) -> Self {
        match last {
            Some(kept) if !changed.shape_changed => kept.reclipped((boxes, rects), input, changed),
            Some(kept) if !changed.every => {
                kept.spliced_or_walked((boxes, rects), input, changed, label_of)
            }
            _ => Self::of(boxes, rects, input),
        }
    }

    /// `self` spliced for the `changed` slots when the change can be
    /// (`order_splice.rs`), else made afresh with the decline counted.
    fn spliced_or_walked(
        self,
        (boxes, rects): (&[LayoutBox], &[BoxRect]),
        input: &PaintInput<'_>,
        changed: &ChangedSlots,
        label_of: LabelOf<'_>,
    ) -> Self {
        let place = |step| label_of(step).map(|label| self.position_of(label));
        let kept = crate::order_splice::Kept {
            up: &input.placement.up,
            top: &self.top,
            order: &self.steps,
            thumbs: &self.thumbs,
            labels: &self.labels,
            label_of,
        };
        let splice =
            match crate::order_splice::plan((boxes, &kept), input.stackings, changed, &place) {
                Ok(splice) => splice,
                Err(reason) => {
                    let mut walked = Self::of(boxes, rects, input);
                    walked.walks.declined = Some(reason);
                    return walked;
                }
            };
        self.spliced(splice, (boxes, rects), input, changed)
    }

    /// `self` with its clips redone under the `changed` slots.
    pub(crate) fn reclipped(
        mut self,
        (boxes, rects): (&[LayoutBox], &[BoxRect]),
        input: &PaintInput<'_>,
        changed: &ChangedSlots,
    ) -> Self {
        let slots = changed.rebuilt.iter().chain(&changed.moved);
        let slots = slots.chain(&changed.reframed).copied();
        let inner = BoxClips {
            boxes,
            rects,
            input,
        };
        let (tree, done) = (&self.tree, &mut self.redo_done);
        self.redone = self.clips.redo_under(slots.collect(), (tree, &inner), done);
        self.walks = OrderWalks {
            clips: self.redone.len(),
            ..OrderWalks::default()
        };
        // what a splice did is the splice's to set, after this
        self.splice_edits = crate::kept_order_splice::SpliceEdits::default();
        self
    }
}

/// What clips read of `boxes` at `rects`: the clip each gives its
/// content, and whether it scrolls.
struct BoxClips<'a, 'b> {
    boxes: &'a [LayoutBox],
    rects: &'a [BoxRect],
    input: &'a PaintInput<'b>,
}

impl ClipInputs for BoxClips<'_, '_> {
    fn inner(
        &self,
        slot: usize,
        own: Option<crate::clip::BoxClip>,
        round: Option<usize>,
    ) -> crate::kept_clips::InnerClip {
        #[cfg(test)]
        FULL_CLIPS.with(|calls| calls.set(calls.get() + 1));
        let inner = crate::clip::inner(self.boxes, self.rects, slot, own, self.input);
        // a framed lane under a rounded clip rounds its frame's clip
        // (`frames_lane_prime.rs`); a scroller's stays refused
        let scrolls = self.scrolls(slot);
        let clips = (own, inner.clip);
        let input = (self.boxes, self.rects, self.input);
        let field_text = crate::clip_refusals::field_text_overlaps(input, slot, clips);
        let overlaps = (inner.overlaps, field_text);
        let refused = crate::clip_refusals::of(&self.boxes[slot], clips, overlaps, scrolls);
        let (in_round, nested) = round.map_or((None, None), |by| {
            let framed = matches!(self.input.placement.framing.get(&slot), Some(Ok(())));
            let clipping = crate::clip::clipping(self.boxes, slot, self.input);
            let is_frame = scrolls || framed;
            let rounds = crate::clip_refusals::rounds_itself(inner.clip, slot);
            let shape = (is_frame, clipping, rounds);
            crate::clip_refusals::in_round_frame(&self.boxes[slot], by, shape)
        });
        crate::kept_clips::InnerClip {
            clip: inner.clip,
            refused: refused.or(in_round),
            rounding: inner.rounding,
            nested,
        }
    }

    fn scrolls(&self, slot: usize) -> bool {
        self.input.stackings.scrolls(slot)
    }

    /// A scroll container clips (`overflow` other than `visible`), so asking whether the box clips
    /// covers it: the mutation that left out `scrolls` failed no test.
    fn plain(&self, slot: usize, in_round: bool) -> bool {
        if crate::clip::clipping(self.boxes, slot, self.input) {
            return false;
        }
        let layout_box = &self.boxes[slot];
        let refused = layout_box.image().is_some()
            || layout_box.surface().is_some()
            || layout_box.svg_shapes().is_some();
        let framed = matches!(self.input.placement.framing.get(&slot), Some(Ok(())));
        !in_round || !(refused || framed)
    }

    fn lane_frame(&self, slot: usize) -> bool {
        self.input
            .placement
            .framed
            .get(slot)
            .copied()
            .unwrap_or(false)
    }
}

/// The slots of `steps`' thumb steps.
fn thumbs(steps: &[Step]) -> Vec<usize> {
    let thumb = |step: &Step| matches!(step, Step::Thumb(_)).then(|| step.index());
    steps.iter().filter_map(thumb).collect()
}

#[path = "kept_order_labels.rs"]
mod labels;

#[path = "kept_order_walks.rs"]
mod walks;
