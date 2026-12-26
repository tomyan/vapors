//! A moved slot's kept paint shifted in place (IU3 3c-3e,
//! `docs/plans/iu3.md` "Moved boxes: option (a)"). A box that kept its
//! size and padding and, on each axis, either stayed (the same position
//! bit for bit) or moved by a whole number of device pixels from a
//! whole device pixel, has its items moved by that delta, its items'
//! clip set to its new clip and its own hit cut from its new rect and
//! clip, and its text items' origin and ink made from the new rect; all
//! as paint makes them, from whole numbers or the new values, so the
//! shifted part is, bit for bit, what painting again would make, which
//! a debug build checks (`kept_paint_check.rs`). The clip is read by
//! nothing in a part but its hits (`paint.rs` `clip_to`). A moved slot
//! has three states: kept (its `BoxFrom` unchanged), shifted, or
//! painted again. Painted again: a move on an axis whose positions are
//! not whole device pixels (a fractional scale or scroll), a size or
//! padding change, an item off whole pixels (a shadow with a fractional
//! offset), an item under another clip than the part's, a text item in
//! an element's part, or a part holding inline elements' hits and
//! rects, a range track or a text field's origin, which paint derives
//! from more than the rect. Never shifted on a guess.

use vapors_scene::{Item, Rect, Scene};

use crate::clip::BoxClip;
use crate::kept_box::{BoxFrom, KeptBox};
use crate::kept_shift_items::{shifted_item, text_item, whole_item};
use crate::layout::region::held::Regions;
use crate::layout::{BoxRect, Content, LayoutBox};
use crate::paint::snapped;
use crate::painted::Painted;
use crate::slab::Slabs;
use region_shift::Moved;

#[path = "kept_region_shift.rs"]
mod region_shift;

/// How a kept part moves to show its box at a new rect.
pub(crate) struct Shift {
    pub(crate) slot: usize,
    from: BoxFrom,
    /// The move in device pixels, whole.
    delta: [f32; 2],
    /// The new clip in device pixels, as paint sets it on each item.
    clip: Option<vapors_scene::Clip>,
    /// A region root's part: what its text and hits are made from
    /// (`kept_region_shift.rs`).
    region: Option<Moved>,
}

impl Shift {
    /// The shift of `part`, slot `slot`'s kept paint of `layout_box`;
    /// none for a checked checkbox or a switch, whose mark or knob is
    /// placed from its box by a fraction of its size that `snaps_by`
    /// does not check.
    ///
    /// A region root's part holds its members' paint, which `regions`'
    /// record of it places (`kept_region_shift.rs`).
    pub(crate) fn of_box(
        (slot, part): (usize, &KeptBox),
        layout_box: &LayoutBox,
        from: BoxFrom,
        (scale, regions): (f32, Option<&Regions>),
    ) -> Option<Self> {
        if layout_box.checked() == Some(true) || layout_box.switch() {
            return None;
        }
        let edges = |at| [at, crate::clip::content_box(layout_box, at)];
        let Content::Element(node) = layout_box.content else {
            return Self::of(slot, (part, &layout_box.content), from, (scale, edges));
        };
        if !layout_box.region {
            return Self::of(slot, (part, &layout_box.content), from, (scale, edges));
        }
        Self::of_region((slot, part), (layout_box, node), from, (scale, regions))
    }

    /// [`Shift::of_box`] for the region root `node`'s part.
    // Kept out of line: `of_box` runs for every moved box, and must not
    // grow by this region-only code (E674).
    #[inline(never)]
    fn of_region(
        (slot, part): (usize, &KeptBox),
        (layout_box, node): (&LayoutBox, vapors_dom::NodeId),
        from: BoxFrom,
        (scale, regions): (f32, Option<&Regions>),
    ) -> Option<Self> {
        let regions = regions?;
        let region = (regions.record(node)?, regions.content(node)?);
        let edges = |at| [at, crate::clip::content_box(layout_box, at)];
        // `moved` checks the part's items and hits against the record
        let mut shift = Self::of_frame(slot, part, from, (scale, edges), || true)?;
        let moved = region_shift::moved(part, region, &shift.from, (shift.delta, scale));
        shift.region = Some(moved?);
        Some(shift)
    }

    /// The shift of `part`, slot `slot` holding `content`, to show
    /// `from` at `scale`, when a shift shows it exactly; else `None`,
    /// and the slot is painted again.
    pub(crate) fn of(
        slot: usize,
        (part, content): (&KeptBox, &Content),
        from: BoxFrom,
        at: (f32, impl Fn(BoxRect) -> [BoxRect; 2]),
    ) -> Option<Self> {
        // asked after the frame's cheaper checks, which refuse most
        // boxes whose size changed: the items are walked only then
        let contents = || hits_shiftable(part, content) && items_shiftable(part, content);
        Self::of_frame(slot, part, from, at, contents)
    }

    /// The shift of `part` to show `from`, when its box moved whole
    /// device pixels under one square clip and kept its size, padding
    /// and frame, and `contents` then says its items and hits can be
    /// shifted.
    fn of_frame(
        slot: usize,
        part: &KeptBox,
        from: BoxFrom,
        (scale, edges): (f32, impl Fn(BoxRect) -> [BoxRect; 2]),
        contents: impl FnOnce() -> bool,
    ) -> Option<Self> {
        // A part under a rounded clip is painted again, not shifted: its
        // clip's radii are its rounding box's, which a shift does not read.
        let rounded = |clip: Option<BoxClip>| clip.is_some_and(|clip| clip.rounded_by().is_some());
        if rounded(part.from.clip) || rounded(from.clip) {
            return None;
        }
        let delta = whole_delta(part.from.rect, from.rect, scale)?;
        let (old, new) = (edges(part.from.rect), edges(from.rect));
        let shiftable = snaps_by(&old, &new, delta, scale)
            && part.from.padding == from.padding
            && part.from.frame == from.frame
            && part.own.positions_only_in_scene_and_hits()
            && contents()
            && under_one_clip(part, square_device_clip(part.from.clip, scale));
        let clip = square_device_clip(from.clip, scale);
        shiftable.then_some(Self {
            slot,
            from,
            delta,
            clip,
            region: None,
        })
    }

    /// Moves `kept`'s items and own hit, sets its clip, and notes what
    /// it now shows.
    pub(crate) fn apply_to(self, kept: &mut KeptBox, slabs: &Slabs, scale: f32) {
        let mut texts = self.region.iter().flat_map(|moved| &moved.texts).copied();
        self.shift_scene(&mut kept.own.scene, slabs, scale, &mut texts);
        if let Some(outline) = kept.outline_mut() {
            self.shift_scene(outline, slabs, scale, &mut texts);
        }
        if let Some(moved) = &self.region {
            moved.set_hits(kept);
        } else if let Some((_, hit)) = kept.own.hits.first_mut() {
            *hit = crate::clip::within(
                self.from.clip.map(crate::clip::BoxClip::square_rect),
                self.from.rect,
            );
        }
        kept.from = self.from;
    }

    /// Moves `scene`'s items and sets their clip; a text item is made
    /// from the next of `runs`, a region's runs' places, or from the
    /// part's rect when it is a text box's.
    fn shift_scene(
        &self,
        scene: &mut Scene,
        slabs: &Slabs,
        scale: f32,
        runs: &mut impl Iterator<Item = BoxRect>,
    ) {
        for item in scene.items_mut() {
            *item = match *item {
                Item::Text { text, .. } => {
                    let rect = runs.next().unwrap_or(self.from.rect);
                    text_item(text, rect, slabs, scale)
                }
                moved @ (Item::Shadow(_)
                | Item::Quad(_)
                | Item::Image { .. }
                | Item::Icon { .. }
                | Item::Surface { .. }
                | Item::Shape(_)) => shifted_item(moved, self.delta),
            };
        }
        scene.set_every_clip(self.clip);
    }
}

/// A square clip as the scene takes it (`paint.rs` `device_clip`).
fn square_device_clip(clip: Option<BoxClip>, scale: f32) -> Option<vapors_scene::Clip> {
    crate::paint::device_clip(clip, scale, &|slot| {
        panic!(
            "a kept part under the rounded clip of box slot {slot} was shifted: `Shift::of` \
             paints one again; reproduce with `cargo xtask test`"
        )
    })
}

/// Shifts each of `shifts`' parts in `painted` at `scale`, counting
/// them.
pub(crate) fn apply(painted: &mut Painted, shifts: Vec<Shift>, scale: f32) {
    for shift in shifts {
        let kept = painted.kept_boxes[shift.slot].as_mut().unwrap_or_else(|| {
            panic!(
                "slot {} is shifted but holds no kept paint: paint_partial.rs read it from \
                 one; reproduce with `cargo xtask test`",
                shift.slot
            )
        });
        shift.apply_to(kept, &painted.slabs, scale);
        painted.boxes_shifted += 1;
    }
}

/// The move from `old` to `new` in device pixels, when `new` keeps
/// `old`'s size and each axis stayed or moved whole pixels.
// Exact: a size is kept bit for bit.
#[allow(clippy::float_cmp)]
fn whole_delta(old: BoxRect, new: BoxRect, scale: f32) -> Option<[f32; 2]> {
    let same_size = old.width == new.width && old.height == new.height;
    let dx = axis_delta(old.x, new.x, scale)?;
    let dy = axis_delta(old.y, new.y, scale)?;
    same_size.then_some([dx, dy])
}

/// The move on one axis in device pixels: none when the position is
/// the same bit for bit (adding none changes nothing), else whole when
/// both positions lie on whole device pixels.
// Exact: an unmoved axis is the same bits; a whole number has no fraction.
#[allow(clippy::float_cmp)]
fn axis_delta(old: f32, new: f32, scale: f32) -> Option<f32> {
    if old == new {
        return Some(0.0);
    }
    let (from, to) = (old * scale, new * scale);
    (from.fract() == 0.0 && to.fract() == 0.0).then_some(to - from)
}

/// Whether each of `new`'s boxes snaps (`paint.rs` `snapped`, which
/// rounds half up) to its `old` box's snapped edges moved by `delta`.
/// Half-up rounding moves with a whole delta, but a float sum can
/// round differently after a move, so a move whose edges round
/// differently is painted again.
pub(crate) fn snaps_by(old: &[BoxRect], new: &[BoxRect], delta: [f32; 2], scale: f32) -> bool {
    old.iter().zip(new).all(|(old, new)| {
        let old = snapped(*old, scale);
        let moved = Rect::new(
            old.left + delta[0],
            old.top + delta[1],
            old.right + delta[0],
            old.bottom + delta[1],
        );
        snapped(*new, scale) == moved
    })
}

/// Whether `part`'s hits are made from its rect alone: an element's
/// one hit, its border box cut to its clip, or none; a text run's are
/// its inline elements' fragments, which are not.
fn hits_shiftable(part: &KeptBox, content: &Content) -> bool {
    match content {
        Content::Element(_) => part.own.hits.len() <= 1,
        Content::Text(_) | Content::Vacant => part.own.hits.is_empty(),
    }
}

/// Whether every item of `part` can be shifted exactly: a text item
/// only in a text run's part, whose origin paint takes from its rect;
/// any other item on whole device pixels.
fn items_shiftable(part: &KeptBox, content: &Content) -> bool {
    let shiftable = |item: &Item| match item {
        Item::Text { .. } => matches!(content, Content::Text(_)),
        other => whole_item(other),
    };
    let own = part.own.scene.items().iter().all(shiftable);
    own && part.outline().items().iter().all(shiftable)
}

/// Whether every item of `part` is under `clip`, the part's own, so
/// setting the new clip on every item is what paint does.
fn under_one_clip(part: &KeptBox, clip: Option<vapors_scene::Clip>) -> bool {
    let own = part.own.scene.clips().all(|each| each == clip);
    own && part.outline().clips().all(|each| each == clip)
}

#[cfg(test)]
#[path = "kept_shift_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "kept_shift_refusals_tests.rs"]
mod refusals_tests;

#[cfg(test)]
#[path = "kept_shift_ties_tests.rs"]
mod ties_tests;
