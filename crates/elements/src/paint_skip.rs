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

use rustc_hash::FxHashSet;

use crate::kept_box::BoxFrom;
use crate::kept_order::KeptOrder;
use crate::layout::{BoxRect, Content, Key, LayoutBox};
use crate::paint::PaintInput;
use crate::paint_skip_far::FarRows;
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
    /// The row and slot of each box left unpainted.
    found: Vec<(usize, usize)>,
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
    pub(crate) fn skip(&mut self, slot: usize, from: &BoxFrom, painted: &mut Painted) -> bool {
        let skip = match &self.input.skip {
            Some(exactly) => exactly.contains(&slot),
            // a box painted before is painted again, or its old part
            // would stay
            None => {
                self.kept && !is_painted(painted, slot) && self.cannot_show(slot, from, painted)
            }
        };
        if skip {
            self.found.push((from.frame, slot));
            self.note_visible(slot, painted);
        }
        skip
    }

    fn cannot_show(&mut self, slot: usize, from: &BoxFrom, painted: &Painted) -> bool {
        let Some((row, view)) = self.rows.far_row(from.frame, &painted.frames) else {
            return false;
        };
        let limit = view / 2.0;
        let (top, bottom) = (from.rect.y, from.rect.y + from.rect.height);
        let beside_row = top >= row.y - limit && bottom <= row.y + row.height + limit;
        beside_row && paints_within(slot, &self.boxes[slot], self.input, limit)
    }

    /// Puts an element left unpainted among the visible ones or takes it
    /// out, as painting it would.
    fn note_visible(&self, slot: usize, painted: &mut Painted) {
        if let Content::Element(node) = self.boxes[slot].content {
            if self.input.used[&node].visible {
                painted.visible.insert(node);
            } else {
                painted.visible.remove(&node);
            }
        }
    }

    /// The boxes an earlier paint left unpainted whose row is near now,
    /// each with what it is painted from, but those in `again`. This
    /// paint's are listed with the ones still unpainted.
    pub(crate) fn revealed(
        mut self,
        again: &[(usize, BoxFrom)],
        painted: &mut Painted,
    ) -> Vec<(usize, BoxFrom)> {
        let mut slots = self.unlisted_near(painted);
        list(painted, &self.found);
        if slots.is_empty() {
            return Vec::new();
        }
        let asked: FxHashSet<usize> = again.iter().map(|&(slot, _)| slot).collect();
        slots.retain(|slot| !asked.contains(slot));
        slots.sort_unstable();
        slots.dedup();
        let clips = &self.order.clips;
        let from = |slot| {
            let clip = (clips.own(slot), clips.frame(slot));
            (slot, BoxFrom::of((self.boxes, self.rects), clip, slot))
        };
        slots.into_iter().map(from).collect()
    }

    /// Takes the near rows' boxes off `painted`'s list; those of them
    /// still unpainted.
    fn unlisted_near(&mut self, painted: &mut Painted) -> Vec<usize> {
        let mut slots = Vec::new();
        if painted.unpainted.is_empty() {
            return slots;
        }
        for lane in painted.frames.lane_containers() {
            for row in self
                .rows
                .rows_to_paint(lane, &painted.frames, &painted.unpainted)
            {
                let listed = painted.unpainted.remove(&row).unwrap_or_default();
                let still = listed
                    .into_iter()
                    .filter(|&slot| self.is_unpainted(slot, row, painted));
                slots.extend(still);
            }
        }
        slots
    }

    /// Whether `slot`, listed under `row`, still holds an unpainted box
    /// of that row.
    fn is_unpainted(&self, slot: usize, row: usize, painted: &Painted) -> bool {
        let held = self.boxes.get(slot).map(|held| &held.content);
        held.is_some_and(|content| !matches!(content, Content::Vacant))
            && !is_painted(painted, slot)
            && self.order.clips.frame(slot) == row
    }
}

fn is_painted(painted: &Painted, slot: usize) -> bool {
    painted.kept_boxes.get(slot).is_some_and(Option::is_some)
}

/// Lists the boxes `found`, each once, under their rows.
fn list(painted: &mut Painted, found: &[(usize, usize)]) {
    for of_row in found.chunk_by(|a, b| a.0 == b.0) {
        let listed = painted.unpainted.entry(of_row[0].0).or_default();
        let is_new = listed.is_empty();
        listed.extend(of_row.iter().map(|&(_, slot)| slot));
        if !is_new {
            listed.sort_unstable();
            listed.dedup();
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
        painted.unpainted.remove(&slot);
        if let (false, Key::Element(node)) = (is_painted(painted, slot), key) {
            painted.visible.remove(&node);
        }
    }
}

#[cfg(test)]
#[path = "paint_skip_tests.rs"]
mod tests;
