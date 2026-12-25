//! Taffy's cache trait for the box tree, and the note of how each box
//! was asked (`LayoutBox::asked`), which `isolated.rs` replays.

use taffy::{CacheTree, LayoutInput, LayoutOutput, NodeId};

use super::super::asked::Asked;
use super::super::boxes::{Content, LayoutBox};
use super::super::width_free::Free;
use super::BoxTree;

impl BoxTree<'_> {
    /// Clears the cache, hoisted list and asked inputs of each slot.
    pub(crate) fn clear(&mut self, slots: &[usize]) {
        // No test fails without this drop: a cleared box makes its
        // lane's child stale, and a lane with a stale child is not
        // answered aside for the rest of the layout (`answers_aside`).
        // Dropped all the same, so a kept lane never rests on that
        // alone.
        self.asides.clear();
        for &slot in slots {
            let layout_box = &mut self.boxes[slot];
            layout_box.baseline_row = None;
            layout_box.baseline_row_reused = false;
            layout_box.clear_answers();
            layout_box.hoisted.clear();
            layout_box.asked.clear();
            layout_box.asked_overflowed = false;
            self.stale.insert(slot);
        }
    }

    /// Notes `asked` among the ways the box at `id` was asked: every
    /// way misses the cache the first time, so the list is the ways
    /// asked since the cache was cleared. A size query answered with
    /// margins misses every time (the cache keeps no such answer), and
    /// a box asked the same way answers the same until its cache is
    /// cleared; one that answers otherwise has its recorded answer
    /// disowned (`Unknown` on replay) and counted. A box asked more
    /// than `ASKED_LIMIT` ways records none until its cache is cleared.
    pub(in crate::layout) fn note_asked(&mut self, id: NodeId, asked: Asked) {
        let node = self.node_mut(id);
        if node.asked_overflowed {
            return;
        }
        match node.asked.iter().position(|noted| noted.same_way(&asked)) {
            Some(at) if node.asked[at].answered != asked.answered => {
                node.asked.make_mut()[at].answered = None;
                self.disowned += 1;
            }
            Some(_) => {}
            None => note_new_way(node, asked),
        }
    }
}

/// The most ways a box records being asked. Each way is about 92
/// bytes; a 400-width drag asked a flex-column row 1,201 ways (3 per
/// width: two size queries and a layout; `isolated_record_tests.rs`),
/// about 110 KB per row. Taffy's cache keeps 10 entries (9 size
/// queries, 1 layout), so the replay of a way beyond those reads
/// `Unknown` in any case; 16 holds five passes of a flex row.
pub(in crate::layout) const ASKED_LIMIT: usize = 16;

/// Notes `asked`, a way `node` was not asked before, or abandons the
/// record at the limit: the ways already asked stay load-bearing for
/// the parent's layout, so a shorter record could not be replayed.
fn note_new_way(node: &mut LayoutBox, asked: Asked) {
    if node.asked.len() < ASKED_LIMIT {
        node.asked.push(asked);
        return;
    }
    node.asked.clear();
    node.asked_overflowed = true;
}

/// The most boxes, text leaves included, the width-free walk visits
/// under one box. Unbounded, it raised a flat4v one-row edit to 5.8
/// times main's instructions (a store near the root walked the page).
const WALK_BUDGET: usize = 32;

impl BoxTree<'_> {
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
        if super::super::width_free::switched_off() {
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
    /// a flex container with no item that grows.
    fn box_width_free(&self, node: &LayoutBox) -> bool {
        let grows = |&child: &usize| self.boxes[child].style.flex_grow != 0.0;
        node.width_free
            && node.hoisted.is_empty()
            && !node.fixed_text
            && !node.baseline_row_site
            && !(node.style.display == taffy::Display::Flex && node.children.iter().any(grows))
    }
}

impl CacheTree for BoxTree<'_> {
    fn cache_get(&mut self, id: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        let stored = self.node(id).width_free_cache.is_some();
        // The rule again, as a second guard: a descendant restyled since
        // the store already clears this cache (`isolated.rs` Differs), so
        // no test fails without it.
        let free = stored.then(|| self.width_free(id)).flatten();
        let node = self.node_mut(id);
        let width_free = node.width_free_cache.as_deref_mut();
        let hit = free
            .zip(width_free)
            .and_then(|(free, cache)| free.lookup(cache, inputs));
        if let Some(output) = hit {
            node.width_free_hit = true;
            return Some(output);
        }
        let key = super::super::fixed_text::cache_key(
            node.fixed_text && node.hoisted.is_empty(),
            &node.style,
            inputs,
        );
        node.cache.get(&key)
    }

    fn cache_store(&mut self, id: NodeId, inputs: &LayoutInput, output: LayoutOutput) {
        let free = self.width_free(id);
        let node = self.node_mut(id);
        if free.is_some_and(|free| free.unconstrained(inputs, &output)) {
            node.width_free_cache
                .get_or_insert_default()
                .store(&super::super::width_free::key(inputs), output.clone());
        } else if inputs.run_mode == taffy::RunMode::PerformLayout {
            // A final layout lays the children out again, so an older
            // width-free final answer no longer matches them: drop it.
            // A measure can lay out grandchildren too (taffy block.rs,
            // perform_child_layout) and does not drop it; review found
            // no page where a later width-free final hit then leaves them
            // as measured, and no test reaches that case.
            node.width_free_cache = None;
        }
        // The exact key as well, so an ask the width-free lookup refuses
        // (its rule failing since the store) is answered as without it.
        let key = super::super::fixed_text::cache_key(
            node.fixed_text && node.hoisted.is_empty(),
            &node.style,
            inputs,
        );
        node.cache.store(&key, output);
    }

    fn cache_clear(&mut self, id: NodeId) {
        let node = self.node_mut(id);
        node.baseline_row = None;
        node.baseline_row_reused = false;
        node.clear_answers();
        node.asked.clear();
        node.asked_overflowed = false;
    }
}
