//! The boxes of a framed lane's far rows left unpainted until a paint
//! finds their row near.
//!
//! A near row meets its lane's view grown by one view above and below
//! (`paint_skip_far.rs`). A box of any other row is left unpainted when
//! it lies within half a view of its row and paints at most half a view
//! past itself (`paint_skip_reach.rs`), so it cannot reach the view. Its
//! place in paint order, its clip, its map entries and whether it is
//! visible are kept as a painted box's are; it has no part, so no items,
//! hits, cursor or extents. A box is asked about only where `to_paint`
//! would paint it again, so no walk over the boxes is added. A debug
//! build holds every update to a paint of every box
//! (`paint_skip_check.rs`).

use crate::kept_box::BoxFrom;
use crate::kept_order::KeptOrder;
use crate::layout::{BoxRect, Content, Key, LayoutBox};
use crate::paint::{PaintInput, finite, snapped};
use crate::paint_skip_far::FarRows;
use crate::paint_skip_list::Left;
use crate::paint_skip_reach::paints_within;
use crate::painted::Painted;

/// Which boxes one paint leaves unpainted, and which it paints that an
/// earlier one left.
pub(crate) struct Skips<'a> {
    boxes: &'a [LayoutBox],
    rects: &'a [BoxRect],
    order: &'a KeptOrder,
    input: &'a PaintInput<'a>,
    /// Whether the paint keeps the last one's parts. One that does not
    /// paints every box, so each text layout is held by a part from the
    /// start and the text cache keeps it.
    kept: bool,
    rows: FarRows<'a>,
    /// The boxes this paint leaves unpainted.
    found: Vec<Left>,
}

impl<'a> Skips<'a> {
    pub(crate) fn new(
        (boxes, rects, order): (&'a [LayoutBox], &'a [BoxRect], &'a KeptOrder),
        input: &'a PaintInput<'a>,
        kept: bool,
    ) -> Self {
        Self {
            boxes,
            rects,
            order,
            input,
            kept,
            rows: FarRows::new(rects, order),
            found: Vec::new(),
        }
    }

    /// Whether box `slot`, to be painted from `from`, is left unpainted;
    /// it is noted when it is.
    pub(crate) fn skip(&mut self, slot: usize, from: &BoxFrom, painted: &Painted) -> bool {
        let lane = match &self.input.skip {
            Some(exactly) => exactly.get(&slot).copied(),
            // a box painted before is painted again, or its old part
            // would stay
            None if !self.kept || is_painted(painted, slot) => None,
            None => self.lane_hiding(slot, from, painted),
        };
        let Some(lane) = lane else { return false };
        self.found.push(Left {
            lane,
            row: from.frame,
            slot,
            text: matches!(self.boxes[slot].content, Content::Text(_)),
        });
        true
    }

    /// The lane whose far row box `slot` is in, when it cannot show. One
    /// whose place is not finite is painted, which refuses it
    /// (`paint_refusals.rs`).
    fn lane_hiding(&mut self, slot: usize, from: &BoxFrom, painted: &Painted) -> Option<usize> {
        let (lane, row, view) = self.rows.far_row(from.frame, &painted.frames)?;
        let limit = view / 2.0;
        let (top, bottom) = (from.rect.y, from.rect.y + from.rect.height);
        let beside_row = top >= row.y - limit && bottom <= row.y + row.height + limit;
        let hidden = beside_row
            && finite(snapped(from.rect, self.input.scale))
            && paints_within(slot, &self.boxes[slot], self.input, limit);
        hidden.then_some(lane)
    }

    /// The slots of the boxes this paint leaves unpainted.
    pub(crate) fn left(&self) -> Vec<usize> {
        self.found.iter().map(|left| left.slot).collect()
    }

    /// The boxes an earlier paint left unpainted whose row is near now,
    /// each with what it is painted from, but those in `again`. This
    /// paint's are listed with the ones still unpainted. The elements of
    /// the boxes painted now that an earlier paint left are taken out of
    /// the visible ones, for their parts to enter again (`unnoted`).
    pub(crate) fn revealed(
        mut self,
        again: &[(usize, BoxFrom)],
        painted: &mut Painted,
    ) -> Vec<(usize, BoxFrom)> {
        let asked = again.iter().map(|&(slot, _)| slot);
        let held = |slot: &usize| painted.unpainted.holds(*slot);
        let painted_now: Vec<usize> = asked.filter(held).collect();
        let found = self.found.iter().map(|left| left.slot);
        for slot in found.chain(painted_now.iter().copied()) {
            painted.unpainted.clear(slot);
        }
        let mut slots = self.taken_near(painted);
        self.unnoted(painted_now.iter().chain(&slots), painted);
        painted.unpainted.list(&self.found, self.boxes.len());
        slots.sort_unstable();
        let clips = &self.order.clips;
        let from = |slot| {
            let clip = (clips.own(slot), clips.frame(slot));
            (slot, BoxFrom::of((self.boxes, self.rects), clip, slot))
        };
        slots.into_iter().map(from).collect()
    }

    /// Takes the elements of the boxes at `slots`, which an earlier paint
    /// left unpainted and this one paints, out of the visible ones: an
    /// unpainted box has no part whose leaving would take them out, and
    /// the part painting them makes enters them again if they are still
    /// visible (`paint_own.rs`).
    fn unnoted<'s>(&self, slots: impl Iterator<Item = &'s usize>, painted: &mut Painted) {
        for &slot in slots {
            if let Content::Element(node) = self.boxes[slot].content {
                painted.visible.remove(&node);
            }
        }
    }

    /// The boxes of the rows near now, taken off `painted`'s list. Only
    /// lanes with a row listed are searched.
    fn taken_near(&mut self, painted: &mut Painted) -> Vec<usize> {
        let mut slots = Vec::new();
        for lane in painted.unpainted.lanes() {
            let rows = (self.rows).rows_to_paint(lane, &painted.frames, &painted.unpainted);
            for row in rows {
                slots.extend(painted.unpainted.take_row(row));
            }
        }
        slots
    }
}

fn is_painted(painted: &Painted, slot: usize) -> bool {
    painted.kept_boxes.get(slot).is_some_and(Option::is_some)
}

/// Puts each element of the boxes at `left`, which this paint leaves
/// unpainted, among the visible ones or takes it out, as painting it
/// would. It runs after the dropped parts leave (`paint_partial.rs`): a
/// dropped part may list the same element, as a node-free row's part
/// lists its members, which are elements of their own once the row is
/// made ordinary, and its leaving takes them out by id.
pub(crate) fn note_left(
    left: &[usize],
    boxes: &[LayoutBox],
    input: &PaintInput<'_>,
    painted: &mut Painted,
) {
    for &slot in left {
        if let Content::Element(node) = boxes[slot].content {
            if input.used[&node].visible {
                painted.visible.insert(node);
            } else {
                painted.visible.remove(&node);
            }
        }
    }
}

/// Forgets the unpainted boxes whose slots are `freed`: they have no part
/// whose drop would take their entries out.
pub(crate) fn freed(painted: &mut Painted, freed: &[(usize, Key)]) {
    if painted.unpainted.is_empty() {
        return;
    }
    for &(slot, key) in freed {
        painted.unpainted.freed(slot);
        if let (false, Key::Element(node)) = (is_painted(painted, slot), key) {
            painted.visible.remove(&node);
        }
    }
}

#[cfg(test)]
#[path = "paint_skip_hide_near_tests.rs"]
mod hide_near;
#[cfg(test)]
#[path = "paint_skip_tests.rs"]
mod tests;
