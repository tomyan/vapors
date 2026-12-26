//! Whether two boxes' contents answer layout the same (`alike.rs`). An
//! element's contents are its natural size, compared beside this. Two
//! runs of text are the same when equal, or, with one style and no
//! inline element, when the second answers every way the first was
//! asked as the first does: the leaf's whole output, size and baselines,
//! at each recorded input. Those are what a copy of the first's cache
//! would answer, so the copy answers as the second's own layout would.
//! A run that holds an inline element is compared with its nodes, so
//! such runs share only when equal, which they never are in two boxes.

use rustc_hash::FxHashMap;
use taffy::{LayoutOutput, NodeId};

use super::alike_hash::Measure;
use super::boxes::Content;
use super::inline::InlineRun;
use super::tree::BoxTree;

impl BoxTree<'_> {
    /// Whether the contents of the boxes at `theirs` and `ours` are
    /// known to answer layout the same.
    pub(super) fn same_content(&mut self, theirs: usize, ours: usize) -> bool {
        match (&self.boxes[theirs].content, &self.boxes[ours].content) {
            (Content::Text(a), Content::Text(b)) if a == b => true,
            (Content::Text(a), Content::Text(b)) => {
                measured_alike(a, b) && self.answers_each_ask(theirs, ours)
            }
            // a region root's box is a leaf: its members are compared at
            // their source (`region_reuse.rs`)
            (&Content::Element(a), &Content::Element(b)) => {
                !self.boxes[theirs].region || self.regions_alike(a, b)
            }
            _ => false,
        }
    }

    /// The unbroken measure of the run at `slot`, when it is a text leaf
    /// without inline elements, for its hash; taken only in a bulk lookup
    /// (`alike.rs` `in_bulk`), at most once a box a layout, kept in
    /// `measures`. Layout may not ask a run its unbroken measure: a cell
    /// of a set width, or one whose text wraps, is asked at its width.
    /// There it is a text layout more a run, which sharing repays only
    /// when other runs measure alike.
    pub(super) fn unbroken(
        &mut self,
        slot: usize,
        measures: &mut FxHashMap<usize, Measure>,
    ) -> Option<Measure> {
        let Content::Text(run) = &self.boxes[slot].content else {
            return None;
        };
        if !run.spans.is_empty() {
            return None;
        }
        if let Some(&measure) = measures.get(&slot) {
            return Some(measure);
        }
        #[cfg(test)]
        MEASURED.with(|measured| measured.borrow_mut().push(slot));
        let layout = self.cache.layout(self.fonts, self.scale, run, None);
        let measure = (layout.width().to_bits(), layout.height().to_bits());
        measures.insert(slot, measure);
        Some(measure)
    }

    /// Whether the leaf at `ours` answers each way the leaf at `theirs`
    /// was asked with the same whole output. `theirs`'s answers are the
    /// text cache's while it keeps them; `ours` is measured at each of
    /// `theirs`'s asks, which layout may not ask it.
    fn answers_each_ask(&mut self, theirs: usize, ours: usize) -> bool {
        if !(self.boxes[theirs].children.is_empty() && self.boxes[ours].children.is_empty()) {
            return false;
        }
        (0..self.boxes[theirs].asked.len()).all(|at| {
            let input = self.boxes[theirs].asked[at].input;
            let (a, b) = (
                self.leaf(NodeId::from(theirs), input),
                self.leaf(NodeId::from(ours), input),
            );
            answers_alike(&a, &b)
        })
    }
}

#[cfg(test)]
thread_local! {
    /// The slots `unbroken` has measured, in order.
    pub(super) static MEASURED: std::cell::RefCell<Vec<usize>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Whether two leaves' answers to one input are the same: the whole
/// output, so a size alike with another baseline differs.
pub(super) fn answers_alike(a: &LayoutOutput, b: &LayoutOutput) -> bool {
    a == b
}

/// Whether two runs differ in their strings at most: one style, both
/// shown or both not, and no inline element in either.
pub(super) fn measured_alike(a: &InlineRun, b: &InlineRun) -> bool {
    a.style == b.style && a.visible == b.visible && a.spans.is_empty() && b.spans.is_empty()
}
