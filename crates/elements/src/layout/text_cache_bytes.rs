//! The text cache's estimated bytes, each read in one pass over its
//! maps, for its tests.

use super::TextCache;
use crate::layout::text_kept::Held;

impl TextCache {
    /// The layouts and shapings kept.
    pub(crate) fn kept_counts(&self) -> (usize, usize) {
        (self.layouts.entries.len(), self.shapes.entries.len())
    }

    /// The unheld bytes capped at `cap` from now on.
    pub(crate) fn set_cap(&mut self, cap: usize) {
        self.budget.set_cap(cap);
    }

    /// The bytes both maps are estimated to hold, each entry once.
    pub(crate) fn kept_bytes(&self) -> usize {
        self.layouts.bytes() + self.shapes.bytes()
    }

    /// The estimated bytes the paint does not hold, which the cap bounds:
    /// a shaping a held layout was broken from counts as held, once.
    pub(crate) fn unheld_bytes(&self) -> usize {
        self.kept_bytes() - self.layouts.held_bytes() - self.shown_shapings_bytes()
    }

    /// The bytes of the shapings held layouts were broken from, each
    /// once: found by key, as the trim finds them (a layout's shape key
    /// may be another `Rc` equal to the map's).
    fn shown_shapings_bytes(&self) -> usize {
        let shown: rustc_hash::FxHashMap<_, usize> = (self.layouts.entries.values())
            .filter(|entry| entry.value.held())
            .filter_map(|entry| self.shapes.entries.get_key_value(&entry.value.shape))
            .map(|(key, entry)| (std::rc::Rc::as_ptr(key), entry.bytes))
            .collect();
        shown.values().sum()
    }
}
