//! The work one update of the dashboard did, as the microbench reads it
//! (`docs/perf/microbench.md`): thirteen of its `UpdateCounts`, and how
//! many order rows it shows.
use crate::app::Mounted;
use crate::headless::by_class;
use vapors_elements::UpdateCounts;

/// What one update did, of the counts the microbench gates on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    /// `.order-row` elements in the document after the update.
    pub rows_shown: usize,
    /// Elements the style phase restyled.
    pub elements_restyled: usize,
    /// Layout boxes built from the styled tree.
    pub boxes_built: usize,
    /// Times Taffy asked a box for its layout: cache hits, hidden layouts and
    /// reused baseline rows included.
    pub layout_calls: usize,
    /// Times Taffy laid a box out instead of reading its cache.
    pub boxes_laid_out: usize,
    /// Elements whose box children an insert or remove edited in place.
    pub children_edited: usize,
    /// Elements whose inserts and removes were built shallow instead, or
    /// built by an ancestor when they have no box.
    pub children_edits_declined: usize,
    /// Paint order spliced for inserted and removed boxes (1 or 0).
    pub order_splices: usize,
    /// Paint order walked over the whole tree (1 or 0).
    pub order_walks: usize,
    /// Boxes whose rect layout worked out again.
    pub boxes_placed: usize,
    /// Boxes paint drew.
    pub boxes_painted: usize,
    /// Boxes that moved or were cut by another clip whose kept paint was
    /// shifted instead of drawn.
    pub boxes_shifted: usize,
    /// Scene items paint built.
    pub scene_items_built: usize,
}

impl Work {
    /// The work of `mounted`'s last update.
    pub(crate) fn last(mounted: &Mounted) -> Self {
        let doc = mounted.document.borrow();
        Self::of(by_class(&doc, "order-row").len(), &doc.update_counts())
    }

    fn of(rows_shown: usize, counts: &UpdateCounts) -> Self {
        Work {
            rows_shown,
            elements_restyled: counts.elements_restyled,
            boxes_built: counts.boxes_built,
            layout_calls: counts.layout_calls,
            boxes_laid_out: counts.boxes_laid_out,
            children_edited: counts.children_edited,
            children_edits_declined: counts.children_edits_declined,
            order_splices: counts.order_splices,
            order_walks: counts.order_walks,
            boxes_placed: counts.boxes_placed,
            boxes_painted: counts.boxes_painted,
            boxes_shifted: counts.boxes_shifted,
            scene_items_built: counts.scene_items_built,
        }
    }

    /// Each count as (name, value), in declaration order.
    #[must_use]
    pub fn named(&self) -> [(&'static str, usize); 13] {
        [
            ("rows_shown", self.rows_shown),
            ("elements_restyled", self.elements_restyled),
            ("boxes_built", self.boxes_built),
            ("layout_calls", self.layout_calls),
            ("boxes_laid_out", self.boxes_laid_out),
            ("children_edited", self.children_edited),
            ("children_edits_declined", self.children_edits_declined),
            ("order_splices", self.order_splices),
            ("order_walks", self.order_walks),
            ("boxes_placed", self.boxes_placed),
            ("boxes_painted", self.boxes_painted),
            ("boxes_shifted", self.boxes_shifted),
            ("scene_items_built", self.scene_items_built),
        ]
    }
}
