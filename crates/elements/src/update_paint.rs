//! An update's paint: the last one kept, or a new one
//! (`kept_paint.rs`).

use crate::changed_slots::ChangedSlots;
use crate::document::Document;
use crate::kept_paint::{PaintedFrom, keep, paint_all};
use crate::layout::{LayoutBox, Rebuilt};
use crate::paint::PaintInput;
use crate::paint_order::{Patched, Stackings};
use crate::painted::Painted;
use crate::style::UsedMap;

impl Document {
    /// Each slot's stacking in `boxes`, for paint order and scroll
    /// chains: `last`'s patched for `rebuilt`, or every one made when
    /// nothing is kept; and whether a rebuilt slot's stacking changed.
    /// A debug build checks them against stackings made afresh.
    pub(crate) fn stackings(
        &mut self,
        boxes: &[LayoutBox],
        rebuilt: &Rebuilt,
        last: Option<&mut Painted>,
    ) -> (Stackings, Patched) {
        let used = &self.kept.as_ref().expect("styled keeps the styles").used;
        let kept = last.filter(|_| !rebuilt.every);
        let (stackings, patched, made) = patched_or_made(kept, boxes, used, rebuilt);
        self.counts.stackings_computed = made;
        if cfg!(debug_assertions) {
            stackings.assert_matches(&Stackings::of(boxes, used));
        }
        (stackings, patched)
    }

    /// `last` when it shows what a paint made from `from` would after
    /// an update that changed the `changed` slots, else a new paint of
    /// `boxes`.
    pub(crate) fn paint_or_keep(
        &mut self,
        last: Option<Painted>,
        (boxes, stackings): (&[LayoutBox], &Stackings),
        (from, lanes): (&PaintedFrom, &crate::layout::SharedLanes),
        changed: &ChangedSlots,
    ) -> (Painted, crate::paint_refusals::Refused) {
        let track_hover_fills = self.hovered_fill_site().is_some();
        let page = (self.root(), self.body());
        let used = &self.kept.as_ref().expect("styled keeps the styles").used;
        let text = (&mut self.fonts, &mut self.texts);
        let places = (&self.scroll, lanes, &*self.shapes);
        let mut input = PaintInput::new((used, stackings), page, text, places, from);
        input.track_hover_fills = track_hover_fills;
        #[cfg(test)]
        if self.boxes.regions_on {
            input.regions = Some(&*self.boxes.regions);
        }
        #[cfg_attr(
            not(test),
            expect(unused_mut, reason = "only test builds refresh the regions held")
        )]
        let mut painted = match last {
            Some(kept) if kept.from.shows(from, changed) => {
                keep(kept, boxes, &from.placement.rects, &mut input)
            }
            last => {
                let painted = paint_all(boxes, &from.placement.rects, &mut input, (last, changed));
                self.counts.note_paint(&painted);
                painted
            }
        };
        #[cfg(test)]
        if self.boxes.regions_on {
            painted.regions = crate::painted_members::SharedRegions::Held(std::rc::Rc::clone(
                &self.boxes.regions,
            ));
        }
        let scrolls = |slot| stackings.scrolls(slot);
        let lanes = lanes.borrow();
        crate::frames_check::assert_frames_follow_placement(
            &painted.frames,
            from,
            (&scrolls, &lanes),
        );
        let refused = crate::paint_refusals::Refused {
            unplaced: input.unresolvable,
            long_chains: input.long_chains,
            rounded: crate::clip_refusals_report::by_slot(
                painted.order.clips.refused(),
                input.frame_refused,
            ),
            ticks: input.refused_ticks.into_inner(),
        };
        (painted, refused)
    }
}

/// `last`'s stackings patched for `rebuilt`, else every slot's made
/// from `boxes`; what the patch found (every slot restacked, when every
/// one is made); and how many were made.
fn patched_or_made(
    last: Option<&mut Painted>,
    boxes: &[LayoutBox],
    used: &UsedMap,
    rebuilt: &Rebuilt,
) -> (Stackings, Patched, usize) {
    if let Some(painted) = last {
        let (patched, found) = std::mem::take(&mut painted.stackings).patched(boxes, used, rebuilt);
        return (patched, found, rebuilt.count());
    }
    let made = Stackings::of(boxes, used);
    let held = made.held();
    let every = Patched {
        restacked: true,
        freed_stacked: true,
        freed_tops: true,
        freed_layers: Vec::new(),
    };
    (made, every, held)
}
