//! Region evaluation (E559 P2, a1): a region root's box is a leaf, and
//! when layout misses its cache the evaluator lays its members out and
//! answers for the root. Behind this trait so that a compiled solver can
//! replace the first evaluator (`region/region_nested.rs`, a nested box
//! tree) without touching layout.

use taffy::{BlockContext, LayoutInput, LayoutOutput, NodeId};
use vapors_text::FontSystem;

use super::calcs::Calcs;
use super::layout_box::Content;
use super::tree::BoxTree;

/// What an evaluator borrows from the layout it answers in.
// Read only by the evaluator in `region`, which only test builds compile
// until the debug build checks regions (layout/mod.rs); retire the allow
// when `region` is compiled in every build.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct RegionShared<'s> {
    pub(crate) fonts: &'s mut FontSystem,
    pub(crate) cache: &'s mut super::TextCache,
    pub(crate) scale: f32,
    pub(crate) calcs: &'s Calcs,
    pub(crate) lanes_enabled: bool,
}

/// Lays out a region's members for its root.
pub(crate) trait RegionEval {
    /// The layout of `root` (its node and its box's slot) for `inputs`;
    /// in a layout run (`RunMode::PerformLayout`) it keeps where each
    /// member is.
    fn lay_out(
        &mut self,
        root: (vapors_dom::NodeId, usize),
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
        shared: RegionShared<'_>,
    ) -> LayoutOutput;

    /// Whether the members of the region roots `theirs` and `ours` lay
    /// out alike, so `ours` may take `theirs`'s answers (`alike.rs`).
    fn alike(&mut self, theirs: vapors_dom::NodeId, ours: vapors_dom::NodeId) -> bool;

    /// Whether alike region roots may share records at all.
    fn reuses(&self) -> bool;

    /// What `root`'s alike-lookup hash takes in besides its box: its
    /// members' fingerprint while reuse is on, so a root is compared
    /// only with roots of its fingerprint; none with reuse off.
    fn lookup_hash(&mut self, root: vapors_dom::NodeId) -> Option<u64>;

    /// Notes that `ours` (its node and slot) took `theirs`'s answers: it
    /// is owed a copy of `theirs`'s record unless it is laid out after all.
    fn copied(&mut self, theirs: vapors_dom::NodeId, ours: (vapors_dom::NodeId, usize));
}

impl BoxTree<'_> {
    /// Whether the region roots `theirs` and `ours` lay out alike; never
    /// without an evaluator, which no region box is laid out without.
    pub(super) fn regions_alike(
        &mut self,
        theirs: vapors_dom::NodeId,
        ours: vapors_dom::NodeId,
    ) -> bool {
        self.regions
            .as_deref_mut()
            .is_some_and(|eval| eval.alike(theirs, ours))
    }

    /// The lookup hash of the region root `root`, if its evaluator has one.
    pub(super) fn region_lookup_hash(&mut self, root: vapors_dom::NodeId) -> Option<u64> {
        self.regions
            .as_deref_mut()
            .and_then(|eval| eval.lookup_hash(root))
    }

    /// The region root in `id` laid out by the evaluator.
    // Kept out of line of every box's layout dispatch (E674).
    #[inline(never)]
    pub(super) fn region_layout(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        let slot = usize::from(id);
        let Content::Element(root) = self.boxes[slot].content else {
            unreachable!("slot {slot} is a region root, and so an element's box");
        };
        let shared = RegionShared {
            fonts: &mut *self.fonts,
            cache: &mut *self.cache,
            scale: self.scale,
            calcs: self.calcs,
            // a region holds a handful of members: a lane's bookkeeping
            // costs more than the Taffy layout it would spare (E638 (i),
            // region_lanes_off_tests.rs)
            lanes_enabled: false,
        };
        let eval = self.regions.as_deref_mut().unwrap_or_else(|| {
            panic!(
                "region root in slot {slot} laid out with no region evaluator: pass one to \
                 layout::lay_out (layout/region_eval.rs); reproduce with \
                 cargo nextest run -p vapors-elements layout::region"
            )
        });
        eval.lay_out((root, slot), inputs, block, shared)
    }
}
