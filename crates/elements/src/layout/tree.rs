//! Taffy's view of the box tree: its traversal, style, cache and
//! containing-block traits, and the dispatch from a box's display type
//! to Taffy's block, flex and leaf algorithms.

use rustc_hash::FxHashSet;
#[cfg(feature = "grid")]
use taffy::compute_grid_layout;
use taffy::{
    BlockContext, Display, Layout, LayoutInput, LayoutOutput, LayoutPartialTree, NodeId, RunMode,
    Style, TraversePartialTree, TraverseTree, compute_cached_layout, compute_hidden_layout,
    compute_leaf_layout, compute_oof_layout,
};
use vapors_text::FontSystem;

use super::asked::Asked;
use super::boxes::{Content, LayoutBox};
use super::calcs::Calcs;
use super::lane_layout::LaneCounts;
use super::lane_set::Lanes;
use super::measure::measure_text;

/// The boxes, what measuring text needs, and the calcs Taffy may ask for.
pub(crate) struct BoxTree<'f> {
    pub(crate) boxes: crate::slot_list::SlotList<LayoutBox>,
    pub(crate) fonts: &'f mut FontSystem,
    pub(crate) cache: &'f mut super::TextCache,
    pub(crate) scale: f32,
    pub(crate) calcs: &'f Calcs,
    /// The slots laid out or written: what the incremental tests
    /// count, and what placement works out again (`placement.rs`).
    pub(crate) written: super::written::Written,
    /// Calls to `lay_out`, cache hits included.
    pub(crate) calls: usize,
    /// Recorded size answers disowned: a box answered a size query
    /// otherwise than it recorded (`tree_cache.rs`).
    pub(crate) disowned: usize,
    /// The lanes beside the boxes (`lane.rs`), and whether a block
    /// container may be laid out by one: not in the debug check's
    /// fresh layout, which compares a lane with Taffy. That layout
    /// also places every absolute box by Taffy (`tree_oof.rs`).
    pub(crate) lanes: &'f mut Lanes,
    pub(crate) lanes_enabled: bool,
    /// Slots built this update or whose cache this layout cleared, each
    /// once: a lane child among them is laid out again
    /// (`lane_layout.rs`).
    pub(crate) stale: FxHashSet<usize>,
    pub(crate) lane_counts: LaneCounts,
    /// The lanes kept from size queries answered aside in this layout
    /// (`lane_aside.rs`).
    pub(crate) asides: super::lane_aside::Asides,
    /// How many lanes of 32 or more children are laying a child out
    /// around the box being laid out, within its scroll frame
    /// (`lane_lone.rs`).
    pub(crate) under_many: usize,
    /// The first subtree of each likeness this layout (`alike.rs`).
    pub(crate) alike: super::alike::Alike,
    /// The block containers of only absolute children laid out this
    /// layout, by shell (`block_shell.rs`).
    pub(crate) shells: super::block_shell::Shells,
    /// Lays out the region roots' members (`region_eval.rs`); none where
    /// no box is a region root.
    pub(crate) regions: Option<&'f mut dyn super::region_eval::RegionEval>,
    /// Whether a flex box in the row program's form is laid out by the
    /// program's arithmetic (`region_row.rs`) rather than Taffy's: on in
    /// a node-free instance's nested tree (E712), where the template's
    /// rows stand for the regions a node-built row would hold.
    pub(crate) row_programs: bool,
}

impl BoxTree<'_> {
    fn node(&self, id: NodeId) -> &LayoutBox {
        &self.boxes[usize::from(id)]
    }

    fn node_mut(&mut self, id: NodeId) -> &mut LayoutBox {
        &mut self.boxes[usize::from(id)]
    }

    /// A box's layout for `inputs`, from its cache or laid out; a
    /// miss, or a width-free hit, notes how the box was asked
    /// (`LayoutBox::asked`).
    pub(super) fn lay_out(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        self.calls += 1;
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return compute_hidden_layout(self, id);
        }
        let in_block = block.is_some();
        self.seed_alike(id, in_block);
        let output = compute_cached_layout(self, id, inputs, |tree, id, inputs| {
            if let Some(answer) = tree.reuse_baseline_row(id, &inputs) {
                tree.note_asked(id, Asked::of(inputs, in_block, &answer));
                return answer;
            }
            let output = tree.in_scroll_frame(usize::from(id), |tree| {
                let mut output = tree.dispatch(id, inputs, block);
                let laying_out = inputs.run_mode == RunMode::PerformLayout;
                let placed =
                    laying_out && tree.lanes_enabled && tree.place_oof_directly(id, &mut output);
                if laying_out && !placed {
                    compute_oof_layout(tree, id, &mut output);
                }
                output
            });
            if inputs.run_mode == RunMode::PerformLayout && tree.node(id).baseline_row_site {
                tree.remember_baseline_row(id, &inputs, &output);
            }
            tree.note_asked(id, Asked::of(inputs, in_block, &output));
            output
        });
        // A width-free hit is noted as asked, so that a replaced box's
        // replay (`isolated.rs`) puts this ask to its successor too. No
        // test fails without the note: on every test page a rebuild after
        // a kept narrowing settles as resized (`width_free_rebuild_tests.rs`),
        // which never replays it. A page whose rebuilt owner settles in
        // isolation after a width-free hit would pin it.
        if std::mem::take(&mut self.node_mut(id).width_free_hit) {
            self.note_asked(id, Asked::of(inputs, in_block, &output));
        }
        output
    }

    fn dispatch(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        self.written.laid_out.push(usize::from(id));
        if self.node(id).region {
            return self.region_layout(id, inputs, block);
        }
        let has_children = !self.node(id).children.is_empty();
        match (self.node(id).style.display, has_children) {
            (Display::None, _) => compute_hidden_layout(self, id),
            (Display::Block, true) => self.lane_or_block(id, inputs, block),
            (Display::Flex, true) => match self.row_programs.then(|| self.row_program(id, &inputs))
            {
                Some(Some(output)) => output,
                _ => self.lane_or_flex(id, inputs),
            },
            #[cfg(feature = "grid")]
            (Display::Grid, true) => {
                self.lane_counts
                    .decline(crate::lane_decline::LaneDecline::Grid);
                compute_grid_layout(self, id, inputs)
            }
            (_, false) => self.leaf(id, inputs),
            (display, true) => unreachable!("{display:?} is refused when styles are read"),
        }
    }

    pub(super) fn leaf(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        let mut output = self.measured_leaf(id, inputs);
        // a replaced element is never empty: margins do not collapse
        // through it, even at 0 x 0, as Chromium lays out an `img`
        // without a `src`
        if self.boxes[usize::from(id)].natural.is_some() {
            output.margins_can_collapse_through = false;
        }
        output
    }

    fn measured_leaf(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        let (fonts, cache, scale, calcs) =
            (&mut *self.fonts, &mut *self.cache, self.scale, self.calcs);
        let node = &self.boxes[usize::from(id)];
        let mut first_baseline = None;
        let mut output = compute_leaf_layout(
            inputs,
            &*node.style,
            |handle, basis| calcs.resolve(handle, basis),
            |known, available| match &node.content {
                Content::Text(run) => {
                    let (size, baseline) =
                        measure_text((fonts, cache), scale, run, known, available);
                    first_baseline = baseline;
                    size
                }
                Content::Vacant => unreachable!("a vacant slot is no box's child"),
                Content::Element(_) => node.natural.map_or(taffy::Size::ZERO, |natural| {
                    if node.style.item_is_replaced {
                        super::replaced::measure(&node.style, inputs.parent_size, known, natural)
                    } else {
                        control_size(&node.style, known, natural)
                    }
                }),
            },
        );
        output.baselines.first = first_baseline;
        output
    }
}

/// The content size of a control with a natural size that is not a
/// replaced box (a checkbox): each axis what layout already knows
/// (a border-box size, less its padding and border), else the natural
/// size; no aspect ratio, so a stretched checkbox keeps its width.
fn control_size(
    style: &taffy::Style,
    known: taffy::Size<Option<f32>>,
    natural: [f32; 2],
) -> taffy::Size<f32> {
    let inset = super::replaced::inset(style);
    let content = |outer: Option<f32>, axis: usize| {
        outer.map_or(natural[axis], |outer| (outer - inset[axis]).max(0.0))
    };
    taffy::Size {
        width: content(known.width, 0),
        height: content(known.height, 1),
    }
}

/// The children of a box, as Taffy ids.
pub(crate) struct Children<'a>(std::slice::Iter<'a, usize>);

impl Iterator for Children<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        self.0.next().copied().map(NodeId::from)
    }
}

impl TraversePartialTree for BoxTree<'_> {
    type ChildIter<'a>
        = Children<'a>
    where
        Self: 'a;

    fn child_ids(&self, id: NodeId) -> Children<'_> {
        Children(self.node(id).children.iter())
    }

    fn child_count(&self, id: NodeId) -> usize {
        self.node(id).children.len()
    }

    fn get_child_id(&self, id: NodeId, index: usize) -> NodeId {
        NodeId::from(self.node(id).children[index])
    }
}

impl TraverseTree for BoxTree<'_> {}

impl LayoutPartialTree for BoxTree<'_> {
    type CustomIdent = String;
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_core_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }

    fn resolve_calc_value(&self, calc: *const (), basis: f32) -> f32 {
        self.calcs.resolve(calc, basis)
    }

    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        let node = self.node_mut(id);
        if node.layout != *layout {
            node.layout = *layout;
            self.written.changed.push(usize::from(id));
        }
    }

    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.lay_out(id, inputs, None)
    }
}

#[path = "tree_cache.rs"]
pub(super) mod cache;
#[path = "tree_containers.rs"]
mod containers;
#[path = "tree_oof.rs"]
mod oof;
#[path = "tree_row_program.rs"]
mod row_program;
#[path = "tree_width_free.rs"]
mod width_free;
