//! Each list's rows that are deferred or built, in document order: what
//! the rows on screen are sought in by halving (`row_defer_seek.rs`).
//! An order is read from the tree again only after its list's children
//! changed or a row of it was deferred that was neither deferred nor
//! built before; an update that does neither reads no list's children.
//! A row built in full for good stays in its order: it has a box, and
//! is sought as a built row is.

use rustc_hash::{FxHashMap, FxHashSet};
use vapors_dom::NodeId;

use super::Rows;
use crate::arena::Arena;
use crate::layout::marks::Marks;

/// The lists' orders.
#[derive(Default)]
pub(crate) struct Orders {
    /// By list.
    rows: FxHashMap<NodeId, Vec<NodeId>>,
    /// The lists whose order is to be read again.
    stale: FxHashSet<NodeId>,
    /// Orders read from the tree so far.
    #[cfg(test)]
    pub(super) reads: usize,
}

impl Orders {
    /// Notes `list`'s rows changed.
    pub(super) fn stale(&mut self, list: NodeId) {
        self.stale.insert(list);
    }

    /// Notes every one of `lists` changed.
    pub(super) fn all_stale(&mut self, lists: &FxHashSet<NodeId>) {
        self.stale.extend(lists);
    }

    /// `list`'s order as last read; empty when never.
    pub(super) fn of(&self, list: NodeId) -> &[NodeId] {
        self.rows.get(&list).map_or(&[], Vec::as_slice)
    }

    /// Whether `list`'s order is as last read.
    pub(super) fn current(&self, list: NodeId) -> bool {
        !self.stale.contains(&list)
    }
}

impl Rows {
    /// Before an update's first pass: each list whose children `marks`
    /// touch, or that is gone, has its order read again.
    pub(super) fn note_lists_marked(&mut self, arena: &Arena, marks: &Marks) {
        let changed = |list: &&NodeId| !arena.contains(**list) || marks.touches(**list);
        let stale: Vec<NodeId> = self.lists.iter().filter(changed).copied().collect();
        self.order.stale.extend(stale);
    }

    /// Reads again the order of each list whose rows changed, forgets
    /// the rows no longer in the tree and the lists with no row left.
    pub(super) fn read_orders(&mut self, arena: &Arena) {
        let stale: Vec<NodeId> = self.order.stale.drain().collect();
        for list in stale {
            #[cfg(test)]
            {
                self.order.reads += 1;
            }
            let old = self.order.rows.remove(&list).unwrap_or_default();
            let new = self.ordered(arena, list);
            // a row moved under another parent is that parent's now
            let gone = |row: &&NodeId| !arena.contains(**row) || parent(arena, **row).is_none();
            for row in old.iter().filter(gone) {
                self.forget(*row);
            }
            if new.is_empty() {
                self.lists.remove(&list);
            } else {
                self.order.rows.insert(list, new);
            }
        }
    }

    /// `list`'s children that are deferred or built, in order; none
    /// when the list is no longer in the tree.
    fn ordered(&self, arena: &Arena, list: NodeId) -> Vec<NodeId> {
        if !arena.contains(list) {
            return Vec::new();
        }
        let held = |row: &NodeId| self.deferred.contains_key(*row) || self.built.contains(row);
        arena.each_child(list).filter(held).collect()
    }

    /// Forgets `row`, no longer in the tree.
    fn forget(&mut self, row: NodeId) {
        self.built_now(row);
        self.built.remove(&row);
        self.leaving.remove(&row);
        self.left.remove(&row);
    }
}

fn parent(arena: &Arena, node: NodeId) -> Option<NodeId> {
    arena.get(node, "row_defer").parent
}
