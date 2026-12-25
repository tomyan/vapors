//! Width-free answers in the box tree (`width_free.rs`): which boxes
//! may give one, and their reads and writes beside Taffy's exact cache
//! (`tree_cache.rs`).

use taffy::{LayoutInput, LayoutOutput, NodeId};

use super::super::boxes::{Content, LayoutBox};
use super::super::width_free::{self, Free};
use super::BoxTree;

/// The most boxes, text leaves included, the width-free walk visits
/// under one box. Unbounded, it raised a flat4v one-row edit to 5.8
/// times main's instructions (a store near the root walked the page).
const WALK_BUDGET: usize = 32;

impl BoxTree<'_> {
    /// The width-free answer the box at `id` holds for `inputs`, if it
    /// still may give one and the answer fits. The rule again, as a
    /// second guard: a restyled descendant clears this cache
    /// (`isolated.rs` Differs), but a rebuilt one that answers as the
    /// box it replaced keeps it (`width_free_rebuild_tests.rs`).
    pub(super) fn width_free_get(
        &mut self,
        id: NodeId,
        inputs: &LayoutInput,
    ) -> Option<LayoutOutput> {
        self.node(id).width_free_answers.as_ref()?;
        let free = self.width_free(id)?;
        let node = self.node_mut(id);
        let output = free.lookup(node.width_free_answers.as_deref()?, inputs)?;
        node.width_free_hit = true;
        Some(output)
    }

    /// Stores `output` width-free when the box at `id` may give it and
    /// it left room in the space offered. A final layout lays the
    /// children out again, so a final layout stored otherwise drops an
    /// older width-free final answer, which no longer matches them. A
    /// measure that lays out grandchildren does not drop it: Taffy does
    /// so only for a float (block.rs `perform_child_layout`; floats are
    /// off) and for baseline-aligned flex items (flexbox.rs
    /// `calculate_children_base_lines`; `box_width_free` refuses them).
    pub(super) fn width_free_store(
        &mut self,
        id: NodeId,
        inputs: &LayoutInput,
        output: &LayoutOutput,
    ) {
        let free = self.width_free(id);
        let node = self.node_mut(id);
        if free.is_some_and(|free| free.unconstrained(inputs, output)) {
            let answers = node.width_free_answers.get_or_insert_default();
            answers.store(&width_free::key(inputs), output);
        } else if inputs.run_mode == taffy::RunMode::PerformLayout {
            node.width_free_answers = None;
        }
    }

    /// Whether the box at `id` may answer width-free (`width_free.rs`):
    /// it and every box below it but a text leaf pass `box_width_free`,
    /// so no descendant can resolve a length against the space the box
    /// is offered, however its parent or Taffy measures it (a block's
    /// content width, block.rs; a flex column's cross sizes, flexbox.rs).
    /// A text leaf below answers by `measure.rs`, filling its space once
    /// it wraps, which the store refuses.
    /// A subtree of more than `WALK_BUDGET` boxes is refused, so the
    /// walk costs a bounded amount per cache probe.
    fn width_free(&self, id: NodeId) -> Option<Free> {
        if width_free::switched_off() {
            return None;
        }
        let root = &self.boxes[usize::from(id)];
        let mut budget = WALK_BUDGET - 1;
        self.subtree_width_free(root, &mut budget)
            .then(|| Free::of(&root.style, self.scale))
    }

    /// Whether `node` and every box below it but a text leaf pass
    /// `box_width_free`, each child counted against `budget`.
    fn subtree_width_free(&self, node: &LayoutBox, budget: &mut usize) -> bool {
        let Some(left) = budget.checked_sub(node.children.len()) else {
            return false;
        };
        *budget = left;
        let mut below = |&child: &usize| {
            let child = &self.boxes[child];
            matches!(child.content, Content::Text(_)) || self.subtree_width_free(child, budget)
        };
        self.box_width_free(node) && node.children.iter().all(&mut below)
    }

    /// Whether `node` alone may answer width-free: its style eligible,
    /// nothing hoisted to it, not a fixed text or baseline-row site, and
    /// not a flex container whose items grow or align by baseline.
    fn box_width_free(&self, node: &LayoutBox) -> bool {
        node.width_free
            && node.hoisted.is_empty()
            && !node.fixed_text
            && !node.baseline_row_site
            && !(node.style.display == taffy::Display::Flex
                && self.items_grow_or_align_by_baseline(node))
    }

    /// Whether one of flex container `node`'s items grows into the width
    /// it is offered, or they align by baseline: Taffy lays those out at
    /// every measure as well as every final layout (flexbox.rs
    /// `calculate_children_base_lines`), so a measure at another width
    /// could leave them otherwise than a kept final answer did.
    fn items_grow_or_align_by_baseline(&self, node: &LayoutBox) -> bool {
        let baseline = taffy::AlignItems::BASELINE;
        let grows_or_aligns = |&child: &usize| {
            let style = &self.boxes[child].style;
            style.flex_grow != 0.0 || style.align_self == Some(baseline)
        };
        node.style.align_items == baseline || node.children.iter().any(grows_or_aligns)
    }
}
