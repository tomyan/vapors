//! The region layout path (E559 P2): each region root the compiler
//! hinted and the build guard admitted is laid out by the nested
//! evaluator, its record kept (`layout/region_nested.rs`).

use super::LaidOutBoxes;
use crate::document::Document;
use crate::layout::region::held::Unseated;
use crate::layout::region::nested::NestedBoxes;
use crate::layout::{KeptBoxes, Placed, Settling, Source, lay_out};
use crate::update::Viewport;

impl Document {
    #[inline(never)]
    pub(super) fn layout_boxes_as_regions(
        &mut self,
        boxes: Placed,
        viewport: Viewport,
        settling: Settling,
        unseated: &Unseated,
    ) -> LaidOutBoxes {
        #[cfg(feature = "e712-node-free")]
        crate::layout::region::nested::PASS.with(|pass| pass.set(pass.get() + 1));
        let text_marks = self.focused_text_marks(viewport.scale);
        let kept = self.kept.as_ref().expect("styled keeps the styles");
        let rows = self.row_defer.asked();
        let (arena, images, kept_boxes) = (&self.arena, &self.images, &mut self.boxes);
        // an admitted root is always asked; its guard build is held first
        let admitted = !kept_boxes.guard_built.is_empty();
        #[cfg(test)]
        let reuse = !kept_boxes.region_reuse_off;
        #[cfg(not(test))]
        let reuse = true;
        let source = std::cell::OnceCell::new();
        let mut lazy = crate::layout::region::lazy::Lazy::new(
            || {
                kept_boxes.evaluator(
                    source.get_or_init(|| region_source(arena, kept, images, text_marks, rows)),
                )
            },
            reuse,
        );
        if admitted {
            lazy.made();
        }
        let texts = (&mut self.fonts, &mut self.texts);
        let size = (viewport.width, viewport.height);
        let laid = lay_out(
            boxes,
            texts,
            viewport.scale,
            size,
            &kept.calcs,
            settling,
            Some(&mut lazy),
        );
        let placed = laid.as_ref().ok().map(|(placed, _)| placed);
        if lazy.is_made() {
            let nested = lazy.take_made();
            self.boxes.keep_laid(nested, placed, unseated);
        } else {
            self.boxes.keep_unasked(placed, unseated);
        }
        laid
    }

    /// Whether this update honours the compiler's region hints: always,
    /// but for the tests' regions-off reference pages
    /// (`KeptBoxes::regions_off`). The run-time guard still verifies
    /// every hinted root and falls back to ordinary boxes.
    #[cfg_attr(
        not(test),
        expect(
            clippy::unused_self,
            reason = "only the test build reads `regions_off`; outside tests every update honours hints"
        )
    )]
    pub(crate) fn regions_honoured(&self) -> bool {
        #[cfg(test)]
        return !self.boxes.regions_off;
        #[cfg(not(test))]
        true
    }
}

/// What the evaluator reads of the document.
fn region_source<'s>(
    arena: &'s crate::arena::Arena,
    kept: &'s crate::restyle::Kept,
    images: &'s crate::images::Images,
    text_marks: Option<(vapors_dom::NodeId, crate::text_marks::TextMarks)>,
    rows: Option<&'s std::cell::RefCell<crate::layout::row_defer::Rows>>,
) -> Source<'s> {
    Source {
        arena,
        used: &kept.used,
        images,
        text_marks,
        regions_on: true,
        guard_built: crate::layout::region::nested::GuardBuilt::default(),
        rows,
    }
}

impl KeptBoxes {
    /// The evaluator of a layout over `source`, holding the kept shapes
    /// and this update's guard builds.
    fn evaluator<'s>(&mut self, source: &'s Source<'s>) -> NestedBoxes<'s> {
        #[cfg(test)]
        {
            self.region_evaluators += 1;
        }
        let mut nested = NestedBoxes::new(source);
        #[cfg(test)]
        {
            nested.reuse = !self.region_reuse_off;
            nested.fingerprints_collide = self.region_fingerprints_collide;
        }
        nested.rows = std::mem::take(&mut self.region_rows);
        nested.node_free_runs = std::mem::take(&mut self.node_free_runs);
        nested.hold_guard_builds(std::mem::take(&mut self.guard_built));
        nested
    }

    /// Keeps what the evaluator `nested` laid out in `placed` (`None`
    /// when layout failed): its counts, shapes and records.
    fn keep_laid(
        &mut self,
        mut nested: NestedBoxes<'_>,
        placed: Option<&Placed>,
        unseated: &Unseated,
    ) {
        nested.finish_copies();
        nested.finish_held();
        self.region_counts = nested.counts;
        self.region_counted = true;
        self.region_rows = std::mem::take(&mut nested.rows);
        self.node_free_runs = std::mem::take(&mut nested.node_free_runs);
        let laid = (
            std::mem::take(&mut nested.records),
            std::mem::take(&mut nested.contents),
        );
        let Some(placed) = placed else { return };
        self.keep_regions(placed, laid, &nested.owed, unseated);
        #[cfg(debug_assertions)]
        self.assert_regions_recorded(placed);
    }

    /// Clears the last layout's region counts, for an update that makes
    /// no evaluator: a layout that asks no root, one with no region
    /// possible (`update_layout.rs`), and the quiet update's shortcut
    /// (`update_quiet.rs`). The counts are already none unless a layout
    /// counted (`region_counted`).
    pub(crate) fn reset_region_counts(&mut self) {
        let none = crate::layout::region::nested::NestedCounts::default();
        if self.region_counted {
            self.region_counts = none;
            self.region_counted = false;
        }
        debug_assert!(
            self.region_counts == none,
            "region counts stand with `region_counted` unset: {:?}; whatever writes `region_counts` sets it \
             (update_layout_regions.rs keep_laid and keep_unasked, around layout/region_held.rs keep_regions); \
             reproduce: cargo nextest run -p vapors-elements layout::region",
            self.region_counts
        );
    }

    /// What a layout that made no evaluator leaves: no root was asked,
    /// the kept shapes were never taken, and only the records and shapes
    /// of roots whose boxes were built again or freed are dropped.
    fn keep_unasked(&mut self, placed: Option<&Placed>, unseated: &Unseated) {
        self.reset_region_counts();
        let Some(placed) = placed else { return };
        if !unseated.is_none() {
            self.keep_regions(placed, Default::default(), &[], unseated);
            // keep_regions counts what it forgets and checks
            self.region_counted = true;
        }
        #[cfg(debug_assertions)]
        self.assert_regions_recorded(placed);
    }
}
