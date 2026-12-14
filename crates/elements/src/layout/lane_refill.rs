//! A lane emptied to be filled again (`lane_fill.rs` `fill_all`).

use super::lane::Lane;
use super::lane_frame::FrameFacts;
use super::lane_kind::LaneKind;
use super::lane_tree::HandleSlots;

impl<K: LaneKind> Lane<K> {
    /// Empties the lane to be filled again with children `gap` apart:
    /// as `Lane::new(gap)` but for its share and height bases, which it
    /// keeps, and `all`, which is off (the fill lays every child out
    /// itself). The lists and maps keep their storage. A lane made a
    /// moment ago to be filled is emptied here for nothing, where a
    /// second lane was made and the first dropped.
    ///
    /// Every field is named: a field added to `Lane` does not compile
    /// until it is emptied here too.
    pub(super) fn refill(&mut self, gap: f64) {
        let Self {
            tree,
            handles,
            slots,
            share: _,
            heights: _,
            height_readers,
            inserted,
            moved,
            pending,
            relative,
            all,
            written,
            #[cfg(debug_assertions)]
            written_starts,
            facts,
            born,
        } = self;
        tree.clear(gap);
        handles.clear();
        *slots = HandleSlots::default();
        height_readers.clear();
        inserted.clear();
        moved.clear();
        pending.clear();
        relative.clear();
        *all = false;
        *written = None;
        #[cfg(debug_assertions)]
        written_starts.clear();
        *facts = FrameFacts::default();
        born.clear();
    }
}

#[cfg(test)]
#[path = "lane_refill_tests.rs"]
mod tests;
