//! The region layout path (E559 P2): each region root the compiler
//! hinted and the build guard admitted is laid out by the nested
//! evaluator, its record kept (`layout/region_nested.rs`).

use super::LaidOutBoxes;
use crate::document::Document;
use crate::layout::{Placed, Settling, lay_out};
use crate::update::Viewport;

impl Document {
    #[inline(never)]
    pub(super) fn layout_boxes_as_regions(
        &mut self,
        boxes: Placed,
        viewport: Viewport,
        settling: Settling,
        unseated: &crate::layout::region::held::Unseated,
    ) -> LaidOutBoxes {
        #[cfg(test)]
        {
            self.boxes.region_evaluators += 1;
        }
        let text_marks = self.focused_text_marks(viewport.scale);
        let kept = self.kept.as_ref().expect("styled keeps the styles");
        let source = crate::layout::Source {
            arena: &self.arena,
            used: &kept.used,
            images: &self.images,
            text_marks,
            regions_on: true,
            guard_built: crate::layout::region::nested::GuardBuilt::default(),
        };
        let mut nested = crate::layout::region::nested::NestedBoxes::new(&source);
        #[cfg(test)]
        {
            nested.reuse = !self.boxes.region_reuse_off;
            nested.fingerprints_collide = self.boxes.region_fingerprints_collide;
        }
        nested.rows = std::mem::take(&mut self.boxes.region_rows);
        nested.hold_guard_builds(std::mem::take(&mut self.boxes.guard_built));
        let texts = (&mut self.fonts, &mut self.texts);
        let size = (viewport.width, viewport.height);
        let laid = lay_out(
            boxes,
            texts,
            viewport.scale,
            size,
            &kept.calcs,
            settling,
            Some(&mut nested),
        );
        nested.finish_copies();
        nested.finish_held();
        self.boxes.region_counts = nested.counts;
        self.boxes.region_rows = std::mem::take(&mut nested.rows);
        let records = (
            std::mem::take(&mut nested.records),
            std::mem::take(&mut nested.contents),
        );
        if let Ok((placed, _)) = &laid {
            self.boxes
                .keep_regions(placed, records, &nested.owed, unseated);
            #[cfg(debug_assertions)]
            self.boxes.assert_regions_recorded(placed);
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
