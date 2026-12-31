//! An update's layout phase: the boxes built again where marked, laid
//! out, and what paint is made from besides them.

use crate::changed_slots::ChangedSlots;
use crate::document::Document;
use crate::error::ElementError;
use crate::kept_paint::PaintedFrom;
#[cfg(debug_assertions)]
use crate::layout::layout_check::{Inputs, check_layout_against_fresh};
use crate::layout::{Key, Placed, Rebuilt, Settling, Slots, Written, lay_out};
use crate::paint_order::Stackings;
use crate::painted::Painted;
use crate::placement::{Changes, LaidOut, Placed as Placing, Placement};
use crate::placement_check::Before;
use crate::update::Viewport;

/// What laying the boxes out gives: them and what layout did, or the failure.
type LaidOutBoxes =
    Result<(Placed, crate::layout::LayoutWork), Box<(String, crate::layout::LayoutWork)>>;

impl Document {
    /// The boxes, built again where marked and laid out for
    /// `viewport`, the slots built and freed, and the slots layout
    /// laid out or wrote.
    pub(crate) fn laid_out(
        &mut self,
        viewport: Viewport,
    ) -> Result<(Placed, Rebuilt, Written), Vec<ElementError>> {
        let (boxes, mut built) = self.rebuilt(viewport.scale);
        self.refuse_late(&built.late_refused)?;
        let settling = Settling {
            changed: std::mem::take(&mut built.changed),
            built: built.slots.clone(),
            lanes: self.lanes_on(),
        };
        let unseated = crate::layout::region::held::Unseated::of(&built);
        let laid_out = self.layout_boxes(boxes, viewport, settling, &unseated);
        let work = match &laid_out {
            Ok((_, work)) => work,
            Err(failed) => &failed.1,
        };
        self.counts.count_layout(work);
        let (slotted, work) = laid_out.map_err(|failed| vec![ElementError::Layout(failed.0)])?;
        // Debug timings include this full build and layout on every
        // update; `layout_check.rs` says what would retire it. A full
        // build is checked too: it lays block containers out by lane,
        // and the check's fresh layout by Taffy. A test whose own
        // oracle compares the same layout each step skips it
        // (`skip_layout_check`).
        #[cfg(debug_assertions)]
        if !self.boxes.skip_layout_check {
            self.check_layout(&slotted, viewport);
        }
        Ok((slotted, built, work.written))
    }

    /// `boxes` laid out for `viewport`; with regions on, each region
    /// root's members by the nested evaluator, their records kept.
    fn layout_boxes(
        &mut self,
        boxes: Placed,
        viewport: Viewport,
        settling: Settling,
        unseated: &crate::layout::region::held::Unseated,
    ) -> LaidOutBoxes {
        let size = (viewport.width, viewport.height);
        if self.regions_honoured() {
            if self.boxes.regions_possible() {
                return self.layout_boxes_as_regions(boxes, viewport, settling, unseated);
            }
            debug_assert!(
                boxes.boxes.iter().all(|b| !b.region),
                "a region box with no standing record and no guard build is laid out with no evaluator \
                 (layout/region_marks.rs regions_possible); reproduce: cargo nextest run -p vapors-elements layout::region"
            );
            self.boxes.reset_region_counts();
        }
        let kept = self.kept.as_ref().expect("styled keeps the styles");
        let texts = (&mut self.fonts, &mut self.texts);
        lay_out(
            boxes,
            texts,
            viewport.scale,
            size,
            &kept.calcs,
            settling,
            None,
        )
    }

    /// Whether this update lays containers out by lane: always, but
    /// for the in-crate lane tests' pages (`KeptBoxes::lanes_off`).
    #[cfg_attr(
        not(test),
        expect(
            clippy::unused_self,
            reason = "only the test build reads `lanes_off`; outside tests every update uses lanes"
        )
    )]
    fn lanes_on(&self) -> bool {
        #[cfg(test)]
        return !self.boxes.lanes_off;
        #[cfg(not(test))]
        true
    }

    /// Debug builds skip the layout check (`layout/layout_check.rs`)
    /// on this document's updates. Only for a test whose own oracle
    /// compares every update's layout with a full update's; it says why
    /// where it calls this.
    #[doc(hidden)]
    pub fn skip_layout_check(&mut self) {
        #[cfg(debug_assertions)]
        {
            self.boxes.skip_layout_check = true;
        }
    }

    /// Panics when `placed`'s layout is not a fresh layout's
    /// (`layout/layout_check.rs`).
    #[cfg(debug_assertions)]
    fn check_layout(&mut self, placed: &Placed, viewport: Viewport) {
        let root = self.root();
        let text_marks = self.focused_text_marks(viewport.scale);
        let kept = self.kept.as_ref().expect("styled keeps the styles");
        let source = crate::layout::Source {
            arena: &self.arena,
            used: &kept.used,
            images: &self.images,
            text_marks,
            regions_on: self.regions_honoured(),
            guard_built: crate::layout::region::nested::GuardBuilt::default(),
            rows: self.row_defer.asked(),
        };
        let layout = Inputs {
            fonts: &mut self.fonts,
            calcs: &kept.calcs,
            viewport,
        };
        // the fresh build reads the rows this update deferred
        let fresh = crate::layout::row_defer::checking(source.rows, || {
            check_layout_against_fresh(placed, &source, root, layout)
        });
        self.boxes.regions.assert_as_fresh(&fresh);
    }

    /// The boxes built again where marked, the rest kept, and the
    /// slots built and freed.
    fn rebuilt(&mut self, scale: f32) -> (Placed, Rebuilt) {
        let root = self.root();
        let text_marks = self.focused_text_marks(scale);
        let kept = self.kept.as_ref().expect("styled keeps the styles");
        kept.calcs.begin();
        let source = crate::layout::Source {
            arena: &self.arena,
            used: &kept.used,
            images: &self.images,
            text_marks,
            regions_on: self.regions_honoured(),
            guard_built: crate::layout::region::nested::GuardBuilt::default(),
            rows: self.row_defer.asked(),
        };
        let afresh = self.boxes.mark_region_roots(&self.arena, &kept.used);
        // a region root evaluated afresh takes no kept layout: one a
        // mark is in or under, or, where the marks were not walked, any
        // this build admits.
        // Relaxed proof: the `None` arm is asked, but no case is known
        // where its answer changes a layout, and no test fails without
        // it. A root admitted after a skipped walk is a region box with
        // no child boxes where its last box had at least one, and
        // lending refuses a box whose children differ (`keep.rs`
        // `lend_from`) whatever this answers. It is kept so that a
        // change to lending does not hand such a root a block's layout;
        // a test whose layout depends on it would retire this note.
        let afresh = |node| match &afresh {
            Some(roots) => roots.contains(&node),
            None => source.guard_built.holds(node),
        };
        let may_keep = |node| kept.may_keep_layout(node) && !afresh(node);
        let (boxes, mut built) = self.boxes.rebuild(&source, root, scale, &may_keep);
        built.late_refused = source.guard_built.take_late();
        {
            debug_assert!(
                self.boxes.guard_built.is_empty(),
                "a box build's guard builds were never taken by its layout (update_layout.rs layout_boxes_as_regions); \
                 reproduce: cargo nextest run -p vapors-elements layout::region"
            );
            self.boxes.region_candidates |= source.guard_built.candidate();
            self.boxes.guard_built = source.guard_built.take();
        }
        self.counts.boxes_built = built.count();
        self.counts.children_edited = built.edits.edited;
        self.counts.boxes_lend_visited = built.lend_visits;
        (self.counts.boxes_taken, self.counts.boxes_vacated) =
            (built.take_counts.taken, built.take_counts.vacated);
        self.counts.children_scanned = built.children_scanned;
        self.counts.children_edits_declined = built.edits.declined;
        self.counts.children_edit_decline = built.edits.decline;
        debug_assert!(
            !boxes.boxes.is_empty() || kept.used[&root].layout.display == taffy::Display::None,
            "no boxes built while html is shown: a box build dropped the root"
        );
        (boxes, built)
    }

    /// What paint is made from besides `placed`'s boxes: the
    /// placement kept in `last`, patched for what layout `written` and
    /// `changed` name (`placement.rs`), which notes the moved slots in
    /// `changed`; the thumbs and the scale.
    pub(crate) fn painted_from(
        &mut self,
        (placed, stackings): (&Placed, &Stackings),
        viewport: Viewport,
        (last, written): (Option<&mut Painted>, &Written),
        changed: &mut ChangedSlots,
    ) -> PaintedFrom {
        let take = |last: &mut Painted| std::mem::take(&mut last.from.placement);
        let mut placement = last.map(take).unwrap_or_default();
        let scrolls = |slot| stackings.scrolls(slot);
        let lanes = placed.lanes.borrow();
        let boxes = LaidOut::new(&placed.boxes, &scrolls, &lanes, viewport.scale);
        let done = self.placed(&mut placement, (&boxes, &placed.slots), (written, changed));
        (changed.moved, changed.offsets_moved) = (done.moved, done.offsets_moved);
        // only framed lanes: a start change elsewhere moved the slot
        let framed = |container| matches!(placement.framing.get(&container), Some(Ok(())));
        let started = written.started.iter().filter(|started| framed(started.0));
        changed.started = started.copied().collect();
        let removed = written
            .lane_removed
            .iter()
            .filter(|removed| framed(removed.1));
        changed.lane_removed = removed.copied().collect();
        changed.scroll_states = done.states_changed;
        changed.reframed = done.reframed;
        self.made_from(placement, viewport.scale)
    }

    /// What paint is made from: `placement`, the thumbs and `scale`.
    fn made_from(&self, placement: Placement, scale: f32) -> PaintedFrom {
        PaintedFrom {
            placement,
            thumb_alpha: self.thumb_alpha,
            scale,
        }
    }

    /// Places `boxes` in `placement` for `changed` and what layout
    /// `written`, and returns what it placed. A debug build checks
    /// the result against a fresh placement (`placement_check.rs`).
    fn placed(
        &mut self,
        placement: &mut Placement,
        (boxes, slots): (&LaidOut<'_>, &Slots),
        (written, changed): (&Written, &ChangedSlots),
    ) -> Placing {
        let scrolled = self.scrolled_slots(slots);
        let since = Changes::since(changed, written, &scrolled);
        let before = cfg!(debug_assertions).then(|| Before::of(&self.scroll, placement));
        let done = placement.place(boxes, &mut self.scroll, &since);
        self.forget_freed(&changed.freed, slots);
        self.counts.boxes_placed = done.count;
        self.counts.boxes_moved = done.moved.len();
        self.counts.scroll_ranges_measured = done.ranges_measured;
        self.counts.lanes_framed = placement.lanes_framed();
        self.counts.lanes_unframed = done.unframed.len();
        self.counts.lane_unframed = done.unframed.first().map(|&(_, decline)| decline);
        self.counts.slots_chained = done.chained;
        self.check_placed(before, (boxes, placement), (&done, changed));
        done
    }

    /// In a debug build, panics when `placement` and the offsets are not
    /// a fresh placement of `boxes` from `before`, or `moved` is not the
    /// slots that moved (`placement_check.rs`).
    fn check_placed(
        &self,
        before: Option<Before>,
        (boxes, placement): (&LaidOut<'_>, &Placement),
        placed: (&Placing, &ChangedSlots),
    ) {
        if let Some(before) = before {
            let kept = (placement, &self.scroll);
            crate::placement_check::assert_same(&before, boxes, kept, placed);
        }
    }

    /// The slots of the containers scrolled since the last update.
    fn scrolled_slots(&mut self, slots: &Slots) -> Vec<usize> {
        let scrolled = self.scroll.take_scrolled();
        scrolled
            .into_iter()
            .filter_map(|node| slots.of(Key::Element(node)))
            .collect()
    }

    /// Drops the offsets of the freed elements that hold no box now.
    fn forget_freed(&mut self, freed: &[(usize, Key)], slots: &Slots) {
        for &(_, key) in freed {
            if let Key::Element(node) = key
                && slots.of(key).is_none()
            {
                self.scroll.forget(node);
            }
        }
    }
}

#[path = "update_layout_regions.rs"]
mod regions;

#[path = "update_late.rs"]
mod late;
