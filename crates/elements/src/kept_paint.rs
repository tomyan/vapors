//! The last update's paint, used again (IU3 3c-1, `docs/plans/iu3.md`).
//! An update that built no box, at the scale the kept paint was made
//! at, in which every box has the rect and the thumbs are shown or
//! hidden as when it was made, paints nothing and shows the kept paint;
//! any other update keeps what it can of it in place
//! (`paint_partial.rs`).
//! Everything else paint reads comes from a box's style or content, and
//! a change to either builds that box again (`layout/marks.rs`). In a
//! debug build the update paints again anyway and asserts the two
//! paints are the same (`kept_paint_check.rs`).

use crate::changed_slots::ChangedSlots;
use crate::layout::{BoxRect, LayoutBox};
use crate::paint::{PaintInput, paint};
use crate::paint_partial::paint_partial;
use crate::paint_refusals::{NotPlaced, TickRefusal};
use crate::paint_skip_check::{assert_listed, assert_unseen, exactly};
use crate::painted::Painted;
use crate::placement::Placement;

/// What the kept paint was made from, besides the boxes.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct PaintedFrom {
    /// Each slot's border box, scroll offsets applied, and what placing
    /// it again needs (`placement.rs`).
    pub(crate) placement: Placement,
    pub(crate) thumb_alpha: u8,
    /// Device pixels per CSS pixel. A scale change builds every box,
    /// but with no box (html `display: none`) none is built.
    pub(crate) scale: f32,
}

impl PaintedFrom {
    /// Whether paint made from `self` shows what a paint made from `now`
    /// would, after an update that changed the `changed` slots: some
    /// kept, none built or moved, no scroll offset or framed row's start
    /// moved (keeping skips the lane bases, `paint_frames.rs`), and the
    /// same thumbs and scale.
    pub(crate) fn shows(&self, now: &Self, changed: &ChangedSlots) -> bool {
        let same = (self.thumb_alpha, self.scale) == (now.thumb_alpha, now.scale);
        let unmoved = changed.moved.is_empty() && changed.offsets_moved.is_empty();
        let unmoved = unmoved && changed.started.is_empty();
        let unmoved = unmoved && changed.scroll_states.is_empty();
        same && !changed.every && changed.built() == 0 && unmoved
    }
}

impl PaintedFrom {
    /// The lane containers its placement frames (`Placement::lanes_framed`).
    pub(crate) fn lanes_framed(&self) -> usize {
        self.placement.lanes_framed()
    }
}

/// `kept`, the last update's paint, for this update, with no hit
/// changed; it holds the text layouts it shows, so the text cache keeps
/// them. A debug build paints
/// `boxes` again and panics, naming each part, when that paint differs
/// from `kept`.
pub(crate) fn keep(
    mut kept: Painted,
    boxes: &[LayoutBox],
    rects: &[BoxRect],
    input: &mut PaintInput<'_>,
) -> Painted {
    if cfg!(debug_assertions) {
        let fresh = fresh_as(&kept, boxes, rects, input);
        crate::kept_paint_check::assert_same(&kept, &fresh);
    }
    kept.hits_changed = crate::kept_hits::HitsChanged::Known(Vec::new());
    kept.frames_worked = 0;
    // no member is drawn by an update that keeps the paint
    kept.members_drawn = 0;
    kept
}

/// A paint of `boxes` at `rects`, keeping `last`'s parts in place where
/// they show what painting again would (`paint_partial.rs`). A debug
/// build paints every box again and panics, naming each part, when that
/// paint differs.
pub(crate) fn paint_all(
    boxes: &[LayoutBox],
    rects: &[BoxRect],
    input: &mut PaintInput<'_>,
    (last, changed): (Option<Painted>, &ChangedSlots),
) -> Painted {
    let painted = paint_partial(boxes, rects, input, last, changed);
    if cfg!(debug_assertions) {
        let fresh = fresh_as(&painted, boxes, rects, input);
        // Relaxed: a paint the update refuses is not shown, and its NaN
        // coordinates equal nothing, themselves included, so it is not
        // compared. Retired when paint stops drawing a box it cannot
        // place, rather than recording it and painting on so the
        // frames, entries and thumbs stay whole (paint_refusals.rs).
        if input.unresolvable.is_empty() {
            crate::kept_paint_check::assert_same(&painted, &fresh);
        }
    }
    painted
}

/// [`fresh`] leaving unpainted what `kept` does, once a paint of every
/// box shows that none of it can be seen or hit (`paint_skip_check.rs`).
fn fresh_as(
    kept: &Painted,
    boxes: &[LayoutBox],
    rects: &[BoxRect],
    input: &mut PaintInput<'_>,
) -> Painted {
    assert_listed(kept);
    if let Some(skipped) = exactly(kept) {
        let whole = fresh(boxes, rects, input);
        assert_unseen(&whole, &skipped);
        input.skip = Some(skipped);
    }
    let fresh = fresh(boxes, rects, input);
    input.skip = None;
    fresh
}

/// A paint of every box, for the debug build's check; the text cache is
/// left as it was, so the check keeps no layout the update would not.
/// The boxes it could not place must be the update's: a box kept or
/// shifted was placed by an update accepted before, so only the boxes
/// painted again can differ; a difference panics naming both lists.
fn fresh(boxes: &[LayoutBox], rects: &[BoxRect], input: &mut PaintInput<'_>) -> Painted {
    let cache = input.cache.clone();
    let unresolvable = std::mem::take(&mut input.unresolvable);
    let long_chains = std::mem::take(&mut input.long_chains);
    let frame_refused = std::mem::take(&mut input.frame_refused);
    let ticks = input.refused_ticks.take();
    let painted = paint(boxes, rects, input);
    let fresh_ticks = input.refused_ticks.replace(ticks);
    assert_same_ticks(&fresh_ticks, &input.refused_ticks.borrow());
    let found = (
        std::mem::replace(&mut input.unresolvable, unresolvable),
        std::mem::replace(&mut input.long_chains, long_chains),
    );
    assert_same_refusals(found, (&input.unresolvable, &input.long_chains));
    let fresh_frame = std::mem::replace(&mut input.frame_refused, frame_refused);
    assert_eq!(
        sorted(fresh_frame),
        sorted(input.frame_refused.clone()),
        "the boxes a rounded frame refuses in a fresh paint differ from the update's (fresh \
         first): the frames in a rounded lane frame (`Clips::nested`) or their places differ \
         between the two (clip_refusals.rs `nested_frames`); \
         reproduce with `cargo xtask test`"
    );
    *input.cache = cache;
    painted
}

/// Panics, naming both lists, when the checkboxes whose tick a fresh
/// paint refuses differ from the update's.
fn assert_same_ticks(fresh: &[TickRefusal], update: &[TickRefusal]) {
    let nodes = |list: &[TickRefusal]| sorted(list.iter().map(|t| t.0).collect());
    assert_eq!(
        nodes(fresh),
        nodes(update),
        "the checkboxes whose tick a fresh paint refuses differ from the update's (fresh first): \
         a kept box hides a tick too large to draw (checkbox_paint.rs); reproduce with \
         `cargo xtask test`"
    );
}

/// Panics, naming both lists, when the boxes a fresh paint could not
/// place or found past `MAX_CLIP_CHAIN` differ from the update's.
fn assert_same_refusals(
    (unplaced, chains): (Vec<NotPlaced>, Vec<(usize, usize)>),
    (update_unplaced, update_chains): (&[NotPlaced], &[(usize, usize)]),
) {
    assert_eq!(
        sorted(chains),
        sorted(update_chains.to_vec()),
        "the boxes whose clip chain a fresh paint finds past MAX_CLIP_CHAIN differ from the \
         update's (fresh first): a kept box's chain changed unseen (clip_chain_frames.rs); \
         reproduce with `cargo xtask test`"
    );
    let slots = |list: &[NotPlaced]| sorted(list.iter().map(|n| n.slot).collect());
    assert_eq!(
        slots(&unplaced),
        slots(update_unplaced),
        "the boxes a fresh paint could not place differ from the update's (fresh first): a \
         kept or shifted box carries a coordinate that is not finite (kept_paint.rs, \
         paint_refusals.rs); reproduce with `cargo xtask test`"
    );
}

fn sorted<T: Ord>(mut list: Vec<T>) -> Vec<T> {
    list.sort_unstable();
    list.dedup();
    list
}

#[cfg(test)]
#[path = "kept_paint_tests.rs"]
mod tests;
