//! The passes of one update of a document that defers rows. Between
//! passes only the rows marked by the settle change: the hover under a
//! resting pointer moves once, after the last pass, as it does where
//! every box is built in one pass. An update that has not settled
//! after the last allowed pass refuses deferral for the document and
//! builds every row in one more pass.

use super::MAX_PASSES;
use crate::document::Document;
use crate::update::Viewport;
use crate::{ElementError, UpdateCounts};

impl Document {
    /// One update of a document that defers rows: passes until every
    /// row that meets its list's window has its boxes, then the hover.
    pub(crate) fn update_deferring(&mut self, viewport: Viewport) -> Result<(), Vec<ElementError>> {
        self.row_defer.hover_held = true;
        let passes = self.passes(viewport);
        self.row_defer.hover_held = false;
        self.rehover_after(passes?);
        Ok(())
    }

    /// Runs passes until one settles; how many ran.
    fn passes(&mut self, viewport: Viewport) -> Result<usize, Vec<ElementError>> {
        let mut earlier = None;
        for pass in 1..=MAX_PASSES {
            self.pass(viewport, pass == 1, &mut earlier)?;
            if !self.another_pass(viewport) {
                self.anchor_lists(viewport);
                return Ok(pass);
            }
            #[cfg(test)]
            if pass == 1 {
                self.row_defer.rows.borrow_mut().repeated += 1;
            }
        }
        self.refuse_rows(viewport, &mut earlier)?;
        Ok(MAX_PASSES + 1)
    }

    /// One pass, its counts added to the `earlier` passes': the counts
    /// are the update's.
    fn pass(
        &mut self,
        viewport: Viewport,
        first: bool,
        earlier: &mut Option<UpdateCounts>,
    ) -> Result<(), Vec<ElementError>> {
        self.begin_pass(viewport, first);
        // read after the pass's marks are made
        let quiet = self.quiet(viewport);
        self.update_pass(viewport, quiet)?;
        if let Some(earlier) = *earlier {
            self.counts = self.counts.after(earlier);
        }
        *earlier = Some(self.counts);
        Ok(())
    }

    /// Settles the rows after a pass; whether another pass is owed.
    fn another_pass(&mut self, viewport: Viewport) -> bool {
        let owed = self.settle_rows(viewport);
        #[cfg(test)]
        if self.row_defer.limit.forced {
            self.note_change();
            return true;
        }
        owed
    }

    /// The update did not settle within [`MAX_PASSES`], which the row
    /// proof excludes: a defect here. Debug builds stop on it. A
    /// release build says so, defers no row of this document again, and
    /// builds every row in one more pass, the same pass an attached
    /// accessibility consumer gets; that pass leaves no row to seek.
    fn refuse_rows(
        &mut self,
        viewport: Viewport,
        earlier: &mut Option<UpdateCounts>,
    ) -> Result<(), Vec<ElementError>> {
        // a test that forces the limit goes on to what a release build does
        #[cfg(test)]
        let forced = self.row_defer.limit.forced;
        #[cfg(not(test))]
        let forced = false;
        assert!(
            forced || !cfg!(debug_assertions),
            "the deferred rows did not settle in {MAX_PASSES} passes: something moved a row \
             between passes (row_defer.rs); reproduce: cargo test -p vapors-elements row_defer"
        );
        tracing::error!(
            passes = MAX_PASSES,
            "vapors-elements: deferred rows did not settle in the allowed passes; this document \
             now builds every row (a defect in row_defer.rs: report the page; reproduce: cargo \
             test -p vapors-elements row_defer)"
        );
        self.row_defer.limit.refused = true;
        self.note_change();
        self.pass(viewport, false, earlier)?;
        let owed = self.settle_rows(viewport);
        debug_assert!(!owed, "a pass that defers nothing left a row to build");
        self.anchor_lists(viewport);
        Ok(())
    }

    /// Moves the hover to what the update's last paint shows, once, as
    /// an update of one pass does (`update.rs` `shown`). After more
    /// than one pass the hit is tested whatever the last paint says
    /// changed: it says what its own pass changed, not the update.
    fn rehover_after(&mut self, passes: usize) {
        let Some(painted) = self.painted.take() else {
            return;
        };
        if passes > 1 {
            self.scene_hits.moved.set(true);
        }
        self.rehover_in(&painted);
        self.painted = Some(painted);
    }

    /// Has every settle answer that another pass is owed, so the next
    /// update that defers reaches the pass limit.
    #[cfg(test)]
    pub(crate) fn force_row_passes(&mut self, on: bool) {
        self.row_defer.limit.forced = on;
    }

    /// Whether an update did not settle, and no row is deferred again.
    #[cfg(test)]
    pub(crate) fn rows_refused(&self) -> bool {
        self.row_defer.limit.refused
    }
}
