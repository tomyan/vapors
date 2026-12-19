//! A removed child's subtree whose nodes were freed, vacated where it
//! was: a freed node is never inserted again, and a new node that takes
//! its arena slot has a new generation, so no box built in the same
//! update has these boxes' keys. Moving them into `Taken`, to be read
//! again, would only move and drop them (gui-click-filter probe 13). A
//! box whose node is still in the document (moved out of the removed
//! child before it was freed, `order_splice_moved.rs`) is taken with its
//! subtree, as before.

use super::{LayoutBox, Placed, Taken};
use crate::arena::Arena;

impl Placed {
    /// Takes out each box of the removed child's subtree at `slot` whose
    /// node is still in `arena` into `taken`, with its subtree (a move:
    /// its boxes may lend their caches), and vacates the rest in place.
    pub(crate) fn take_removed(
        &mut self,
        slot: usize,
        arena: &Arena,
        taken: &mut Taken,
        stack: &mut Vec<usize>,
    ) {
        // Drain each root before starting its next sibling so vacated order is unchanged.
        debug_assert_eq!(stack.len(), 0, "previous root left slots on the stack");
        stack.push(slot);
        while let Some(at) = stack.pop() {
            if self.is_live(at, arena) {
                self.take_subtree(at, taken);
            } else {
                stack.extend(self.vacate_box(at, taken));
            }
        }
    }

    /// Whether the box at `slot` is of a node still in `arena`.
    fn is_live(&self, slot: usize, arena: &Arena) -> bool {
        self.slots.keys[slot].is_some_and(|key| arena.contains(key.node()))
    }

    /// Vacates the box at `slot`: the slot left vacant and keyless, the
    /// box dropped, the slot and key noted in `taken` so the slot is
    /// freed and reported as `take_subtree`'s are; its children.
    fn vacate_box(&mut self, at: usize, taken: &mut Taken) -> Vec<usize> {
        let old = std::mem::replace(&mut self.boxes[at], LayoutBox::vacant());
        let key = self.slots.keys[at]
            .take()
            .unwrap_or_else(|| panic!("slot {at} is in two rebuilt subtrees, or vacant"));
        self.slots.of.remove(&key);
        taken.vacated.push((at, key));
        old.children
    }
}
