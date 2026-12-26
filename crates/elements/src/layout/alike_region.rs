//! Region roots in the lookup of subtrees alike (`alike.rs`): a root is
//! looked up though a leaf, and its evaluator is told of each copy.

use super::Alike;
use crate::layout::boxes::Content;
use crate::layout::tree::BoxTree;

impl BoxTree<'_> {
    /// Tells the evaluator of each region root in ours that took the
    /// answers of the one at its place in theirs (`region_reuse.rs`).
    pub(super) fn note_region_copies(&mut self, alike: &Alike) {
        for (&theirs, &ours) in std::iter::zip(&alike.theirs, &alike.ours) {
            if !self.boxes[ours].region {
                continue;
            }
            let (Content::Element(a), Content::Element(b)) =
                (&self.boxes[theirs].content, &self.boxes[ours].content)
            else {
                unreachable!("region boxes are elements'");
            };
            let (a, b) = (*a, *b);
            if let Some(eval) = self.regions.as_deref_mut() {
                eval.copied(a, (b, ours));
            }
        }
    }

    /// Whether the box at `slot` is a region root not yet asked, which
    /// is looked up though a leaf while records may be reused: its
    /// evaluation is a subtree's layout (`region_reuse.rs`).
    pub(super) fn region_unasked(&self, slot: usize) -> bool {
        let node = &self.boxes[slot];
        node.region
            && self
                .regions
                .as_deref()
                .is_some_and(crate::layout::region_eval::RegionEval::reuses)
            && node.asked.is_empty()
            && !node.asked_overflowed
            && node.cache.is_empty()
    }
}
