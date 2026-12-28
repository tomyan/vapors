//! Paint that keeps the last paint in place (IU3 3c-3d2,
//! `docs/plans/iu3.md` "The scene in stable slots"): the last update's
//! `Painted` is taken, the changed slots' parts are dropped and painted
//! again, and it is returned. Which slots: those built again, and those
//! moved or whose clip was redone whose part was made from other values
//! (`BoxFrom`) and cannot be shifted to them (`kept_shift.rs`); no
//! other kept part is read. Of those with no part, boxes of rows far
//! from the view are left unpainted, and one left by an earlier paint is
//! painted when its row is near (`paint_skip.rs`). A dropped part frees its slab ids and
//! removes its map entries before any part is painted, so a part
//! painted after takes them. The thumbs painted are those of the scroll
//! containers that can have changed (`thumbs_again.rs`). The scene is
//! the parts of the steps that draw walked in paint order
//! (`scene_view.rs`, `drawn_steps.rs`); it equals a full paint's, which
//! a debug build checks (`kept_paint.rs`).

use crate::blocks::IndexCounts;
use crate::changed_slots::ChangedSlots;
use crate::hover_records::Before;
use crate::kept_box::{BoxFrom, KeptBox};
use crate::kept_hits::HitsChanged;
use crate::kept_order::KeptOrder;
use crate::kept_shift::Shift;
use crate::layout::{BoxRect, LayoutBox};
use crate::paint::{PaintInput, started};
use crate::paint_frames;
use crate::paint_partial_damage::DamageRead;
use crate::paint_partial_drawn::{batches_unsorted, drawn_updated, walked};
use crate::paint_partial_read::to_paint;
use crate::painted::Painted;
use crate::repaint::Repaint;
use crate::thumbs_again;

/// Paints `boxes` at `rects`, keeping `last`'s parts in place where
/// they show what painting again would, and patching its maps for the
/// `changed` slots; a new paint of every box when `last` is `None` or
/// every box changed.
pub(crate) fn paint_partial(
    boxes: &[LayoutBox],
    rects: &[BoxRect],
    input: &mut PaintInput<'_>,
    mut last: Option<Painted>,
    changed: &ChangedSlots,
) -> Painted {
    let started = started(input);
    let hover = Before::of(last.as_ref(), &started, input.track_hover_fills);
    let mut damage = DamageRead::of(last.as_ref(), &started, changed);
    let checked = last.as_mut().and_then(|last| last.checked.take());
    let (mut painted, kept_order) = match last {
        Some(last) if !changed.every => restarted(last, &started),
        _ => (started, None),
    };
    let kept = kept_order.is_some();
    let label_of = &|step| painted.drawn.label_of(step);
    let order = KeptOrder::updated(kept_order, (boxes, rects), input, changed, label_of);
    let frames = paint_frames::updated(&mut painted, &order, (boxes, input), (changed, kept));
    let frames_moved_now = frames.moved();
    let (again, shifts, left) =
        to_paint(&order, (boxes, rects), (changed, kept), &mut painted, input);
    let every_box_kept = kept && painted.kept_boxes.len() == boxes.len();
    let unmoved = every_box_kept && !frames_moved_now && in_place(changed, &shifts, &order);
    let prior = hover.read(&painted, &again, unmoved);
    damage.moved(&painted.frames, (&frames, changed));
    damage.before(&painted, (&again, &shifts), changed, boxes.len());
    dropped((&again, &left), changed, (boxes, &*input), &mut painted);
    let shifted: Vec<usize> = shifts.iter().map(|shift| shift.slot).collect();
    crate::kept_shift::apply(&mut painted, shifts, input.scale);
    crate::kept_maps::fill(&mut painted, (boxes, rects, &order), kept, changed);
    let shown_last = kept.then_some(painted.from.thumb_alpha);
    let thumbs = thumbs_again::of_update(&order, (&again, &shifted), changed, (shown_last, input));
    damage.thumbs(&painted, &thumbs);
    let (patched, with_hits) = patched_slots((&again, &shifted, &thumbs), changed);
    let again_slots: Vec<usize> = again.iter().map(|(slot, _)| *slot).collect();
    let mut repaint = Repaint::new(boxes, rects, &order);
    repaint.boxes(again, input, &mut painted);
    let long = crate::clip_chain_frames::long_chains(&order, &mut painted, &again_slots);
    input.long_chains.extend(long);
    let nested = crate::clip_refusals::nested_frames(&order.clips, &painted.frames);
    input.frame_refused.extend(nested);
    repaint.thumbs(&thumbs, input, &mut painted);
    damage.after(&painted, (&again_slots, &shifted), &thumbs);
    drawn_updated(&mut painted, &order, (&patched, with_hits));
    crate::paint_lane_ink::note_painted(&mut painted, input, (walked(&order), &patched));
    if frames_moved_now {
        frames_moved(&mut painted);
    } else if !changed.started.is_empty() {
        lane_rows_moved(&mut painted, &changed.freed);
    }
    painted.damage = damage.finish((&painted, &order), input);
    painted.order = order;
    let prior = prior.filter(|_| thumbs.is_empty());
    painted.receipt = hover.receipt(&painted, input, prior, boxes);
    painted.checked = crate::damage_check::checked(checked, &painted);
    painted
}

/// Whether the update changed no box's place: nothing started, moved,
/// shifted, reframed, freed or scrolled, no shape changed and the paint
/// order kept its shape. Only such a repaint's records can certify fills.
fn in_place(changed: &ChangedSlots, shifts: &[Shift], order: &KeptOrder) -> bool {
    !changed.shape_changed
        && changed.started.is_empty()
        && changed.reframed.is_empty()
        && changed.freed.is_empty()
        && changed.scroll_states.is_empty()
        && changed.offsets_moved.is_empty()
        && changed.moved.is_empty()
        && shifts.is_empty()
        && !order.walks.reshaped()
}

/// After a frame's shift or clip changed: every item and hit in it is
/// elsewhere on the page, so the kept batches' steps are sorted again
/// at the next draw and the hover is tested again.
fn frames_moved(painted: &mut Painted) {
    batches_unsorted(painted);
    painted.hits_changed = HitsChanged::Unknown;
}

/// After only framed lanes' rows moved (started elsewhere): the kept
/// batches searched again in those lanes, at the view's edges, and the
/// hover tested again.
fn lane_rows_moved(painted: &mut Painted, freed: &[(usize, crate::layout::Key)]) {
    crate::paint_partial_drawn::batches_lanes_moved(painted, freed);
    painted.hits_changed = HitsChanged::Unknown;
}

/// The slots whose parts this update paints again, shifts or drops:
/// those painted `again`, the `shifted` and the freed, then the scroll
/// containers whose `thumbs` it paints, which add no hits; and how many
/// come before those.
fn patched_slots(
    (again, shifted, thumbs): (&[(usize, BoxFrom)], &[usize], &[usize]),
    changed: &ChangedSlots,
) -> (Vec<usize>, usize) {
    let again = again.iter().map(|(slot, _)| *slot);
    let freed = changed.freed.iter().map(|(slot, _)| *slot);
    let mut slots: Vec<usize> = again.chain(shifted.iter().copied()).chain(freed).collect();
    let with_hits = slots.len();
    slots.extend(thumbs.iter().copied());
    (slots, with_hits)
}

/// `last` for this update, with `started`'s canvas and scale and its
/// counts cleared; and its paint order, taken.
fn restarted(mut last: Painted, started: &Painted) -> (Painted, Option<KeptOrder>) {
    let order = std::mem::take(&mut last.order);
    (last.canvas, last.canvas_from) = (started.canvas, started.canvas_from);
    last.scale = started.scale;
    (last.boxes_drawn, last.items_built, last.parts_visited_kept) = (0, 0, 0);
    (last.boxes_shifted, last.index_counts) = (0, IndexCounts::default());
    last.members_drawn = 0;
    last.splice_patched = false;
    last.extents.paint_began();
    (last, Some(order))
}

/// Drops the parts of the freed slots, of the slots painted `again`,
/// and of any slot past the boxes, freeing their ids and removing
/// their entries; then notes the visibility of the boxes `left`
/// unpainted, whose elements a dropped part may also have listed
/// (`paint_skip::note_left`).
fn dropped(
    (again, left): (&[(usize, BoxFrom)], &[usize]),
    changed: &ChangedSlots,
    (boxes, input): (&[LayoutBox], &PaintInput<'_>),
    painted: &mut Painted,
) {
    let len = boxes.len();
    let freed = changed.freed.iter().map(|(slot, _)| *slot);
    for slot in freed.chain(again.iter().map(|(slot, _)| *slot)) {
        if let Some(gone) = painted.kept_boxes.get_mut(slot).and_then(Option::take) {
            gone.drop_from(painted);
        }
    }
    let past = len.min(painted.kept_boxes.len());
    let past: Vec<KeptBox> = painted.kept_boxes.drain_from(past).flatten().collect();
    for gone in past {
        gone.drop_from(painted);
    }
    painted.kept_boxes.resize_with(len, || None);
    crate::paint_skip::note_left(left, boxes, input, painted);
}

#[cfg(test)]
#[path = "paint_partial_tests.rs"]
mod tests;
