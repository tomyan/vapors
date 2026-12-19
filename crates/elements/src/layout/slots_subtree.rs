//! Rebuilding one box subtree in its slots (IU3 PR 1b): the subtree's
//! boxes are taken out, the new boxes take the slots their keys held in
//! any taken subtree, and the taken slots no new box takes become
//! vacant. Slots outside the taken subtrees are not touched.

use rustc_hash::{FxHashMap, FxHashSet};
use vapors_dom::NodeId;

use super::super::build_scratch::BuildScratch;
use super::super::owners::KeptChildren;
use super::{Key, LayoutBox, Placed, keys_into, misplaced};

/// The boxes taken out of the rebuilt subtrees, with their keys, by
/// slot, and the slot each taken key held.
#[derive(Default)]
pub(crate) struct Taken {
    pub(crate) boxes: FxHashMap<usize, (Key, LayoutBox)>,
    slots: FxHashMap<Key, usize>,
    /// Each owner edited in place, by slot, with the run of children its
    /// edits changed, derived from their places (`put_edited`): its old
    /// children are moved into its new box, not kept to compare.
    pub(crate) reshaped: FxHashMap<usize, super::super::reshaped::Reshaped>,
    /// Those owners' slots, whose taken boxes' children were moved out
    /// and read empty: `reshaped` refuses to compare them.
    pub(crate) moved_out: FxHashSet<usize>,
    /// The slots of removed subtrees vacated in place, with their keys
    /// (`slots_vacate.rs`): freed and reported like the unclaimed.
    pub(super) vacated: Vec<(usize, Key)>,
    /// Debug builds: those owners' old children, to check the derived run
    /// against the compared one (`Rebuilt::subtrees`).
    #[cfg(debug_assertions)]
    pub(crate) old_children: FxHashMap<usize, Vec<usize>>,
}

impl Taken {
    /// The taken slots no new box took, with the key each held: those
    /// taken out, in ascending slot order, then the vacated, in the
    /// order they were vacated. The map's own order depends on its
    /// hasher, which differs between 32-bit and 64-bit targets, and
    /// paint keeps the order it is given (its dropped parts, its damage
    /// rects). The vacated are not sorted: no map is iterated on the
    /// walk that orders them (owners by slot, each owner's removed
    /// children as recorded or in old child order for a shallow rebuild,
    /// each child's boxes from their `children` lists). A removed subtree
    /// vacates only the boxes whose node was freed.
    pub(crate) fn unclaimed(&self) -> Vec<(usize, Key)> {
        let mut freed: Vec<(usize, Key)> =
            (self.slots.iter().map(|(&key, &slot)| (slot, key))).collect();
        freed.sort_unstable_by_key(|&(slot, _)| slot);
        freed.extend(self.vacated.iter().copied());
        freed
    }

    /// The boxes taken out into `self`, and those vacated in place.
    pub(crate) fn counts(&self) -> super::super::rebuilt::TakenCounts {
        super::super::rebuilt::TakenCounts {
            taken: self.boxes.len(),
            vacated: self.vacated.len(),
        }
    }

    /// The slot `key` held, when its box was taken and not put back.
    pub(crate) fn held(&self, key: Key) -> Option<usize> {
        self.slots.get(&key).copied()
    }
}

impl Placed {
    /// Takes out the boxes of the subtree at `slot` into `taken`,
    /// leaving their slots vacant and keyless.
    pub(crate) fn take_subtree(&mut self, slot: usize, taken: &mut Taken) {
        let mut stack = vec![slot];
        while let Some(at) = stack.pop() {
            stack.extend(self.take_box(at, taken));
        }
    }

    /// Takes out the box at `slot` and the subtrees of its children
    /// other than `kept`'s, which keep their slots and boxes. A kept
    /// child that is an owner too may be taken already, so its key is
    /// read from `taken` when its slot has none. Vacate freed boxes in
    /// place as for an edit, retaining live descendants for lending.
    pub(crate) fn take_shallow(
        &mut self,
        slot: usize,
        (kept, arena): (&KeptChildren, &crate::arena::Arena),
        taken: &mut Taken,
    ) {
        let mut stack = Vec::new();
        for child in self.take_box(slot, taken) {
            let held = |key| matches!(key, Key::Element(node) if kept.get(&node) == Some(&child));
            let key =
                (self.slots.key(child)).or_else(|| taken.boxes.get(&child).map(|(key, _)| *key));
            if !key.is_some_and(held) {
                self.take_removed(child, arena, taken, &mut stack);
            }
        }
    }

    /// Takes out the box at `slot` into `taken`; its children.
    pub(super) fn take_box(&mut self, at: usize, taken: &mut Taken) -> Vec<usize> {
        let old = std::mem::replace(&mut self.boxes[at], LayoutBox::vacant());
        let key = self.slots.keys[at]
            .take()
            .unwrap_or_else(|| panic!("slot {at} is in two rebuilt subtrees, or vacant"));
        self.slots.of.remove(&key);
        let children = old.children.clone();
        taken.slots.insert(key, at);
        taken.boxes.insert(at, (key, old));
        children
    }

    /// Puts `scratch`'s boxes, those of `root`'s subtree in pre-order with
    /// its own first, into slots, leaving the list empty with its
    /// storage: a key `taken` holds takes its slot, a new key the lowest
    /// vacant slot or a new one. A box at an index `kept` names
    /// is a placeholder for the kept box in the slot it gives, which
    /// stays as it is. Appends the slot of each box built to `put`, in
    /// the subtree's order, and returns its root's. The keys and slots
    /// by box index are worked out in `scratch`'s lists, left empty.
    ///
    /// # Panics
    /// A key that holds a slot outside the taken subtrees: a box that
    /// moved without a mark on its old parent. No box, or a placeholder
    /// for the first (`root_slot`).
    pub(crate) fn put_subtree(
        &mut self,
        (root, scratch): (NodeId, &mut BuildScratch),
        kept: &FxHashMap<usize, usize>,
        (taken, put): (&mut Taken, &mut Vec<usize>),
    ) -> usize {
        let BuildScratch { boxes, keys, to } = scratch;
        keys_into(boxes, keys);
        self.targets((keys, kept), taken, to);
        let root_slot = root_slot(root, (to, kept), taken);
        put.reserve(boxes.len() - kept.len());
        for (index, layout_box) in boxes.iter_mut().enumerate() {
            if !kept.contains_key(&index) {
                self.put_box(layout_box, (keys[index], to[index]), to);
                put.push(to[index]);
            }
        }
        // the slots' vacant boxes, swapped out, and the placeholders
        boxes.clear();
        keys.clear();
        to.clear();
        root_slot
    }

    /// The slot each of the boxes with `keys` goes to, written into
    /// `to`, which is empty: a placeholder's kept slot, else the slot
    /// its key takes.
    fn targets(
        &mut self,
        (keys, kept): (&[Key], &FxHashMap<usize, usize>),
        taken: &mut Taken,
        to: &mut Vec<usize>,
    ) {
        debug_assert!(to.is_empty(), "the slots list still holds a subtree's");
        to.extend(
            (keys.iter().enumerate()).map(|(index, &key)| match kept.get(&index) {
                Some(&slot) => slot,
                None => self.slot_for(key, taken),
            }),
        );
    }

    /// Puts `layout_box`, with `key`, in `slot`, its children's indices
    /// mapped to slots by `to`, by swapping it with the slot's vacant
    /// box rather than moving it out of the build list and in.
    fn put_box(&mut self, layout_box: &mut LayoutBox, (key, slot): (Key, usize), to: &[usize]) {
        self.hold(key, slot);
        // a container built again starts its lane afresh, after lending
        self.lanes.borrow_mut().rebuilt.push(slot);
        for child in &mut layout_box.children {
            *child = to[*child];
        }
        std::mem::swap(&mut self.boxes[slot], layout_box);
    }

    /// Drops the lanes of the containers built again (`put_box`), each
    /// to start afresh, once the boxes are lent their caches: a lane puts
    /// its children's starts back in the layouts they hold then, which
    /// a container lent its cache, not laid out again, keeps (section
    /// 11.2).
    pub(crate) fn drop_lanes(&mut self) {
        let mut lanes = self.lanes.borrow_mut();
        for slot in std::mem::take(&mut lanes.rebuilt) {
            lanes.remove(slot, &mut self.boxes);
        }
    }

    /// Records that `key` holds `slot`.
    pub(super) fn hold(&mut self, key: Key, slot: usize) {
        let earlier = self.slots.of.insert(key, slot);
        assert!(earlier.is_none(), "box key {key:?} placed twice");
        self.slots.keys[slot] = Some(key);
    }

    /// The slot `key` takes, growing the boxes for a new one.
    pub(super) fn slot_for(&mut self, key: Key, taken: &mut Taken) -> usize {
        assert!(
            self.slots.of(key).is_none(),
            "box key {key:?} is built again but holds a slot outside every rebuilt subtree; \
             a change missed a box mark (IU3)"
        );
        if let Some(slot) = taken.slots.remove(&key) {
            return slot;
        }
        if let Some(slot) = self.slots.free.pop() {
            return slot;
        }
        let slot = self.boxes.len();
        // grown by a quarter, not doubled (`slot_list.rs`); a box is at most
        // 736 bytes on 64-bit (`layout_box.rs` checks it). Each growth
        // copies every box; chunked storage, as the blocks of #288, is the
        // follow-up if that shows in inserts.
        self.slots.keys.push(None);
        self.boxes.push(LayoutBox::vacant());
        slot
    }

    /// Frees the taken slots no new box took, once every subtree is put.
    pub(crate) fn free_taken(&mut self, taken: &Taken) {
        debug_assert!(
            taken
                .vacated
                .iter()
                .all(|&(_, key)| self.slots.of(key).is_none()),
            "a vacated box's key holds a slot: a box built this update has the key of a freed \
             node, or the vacate kept its key (`slots_vacate.rs`)"
        );
        let vacated = taken.vacated.iter().map(|&(slot, _)| slot);
        let freed = taken.slots.values().copied().chain(vacated);
        let count = taken.slots.len() + taken.vacated.len();
        for slot in freed.clone() {
            self.lanes.borrow_mut().forget(slot);
        }
        self.slots.release(freed, count);
        debug_assert_eq!(
            misplaced(&self.boxes),
            None,
            "a walk from the root reaches a vacant slot or misses a box"
        );
    }
}

impl super::Slots {
    /// All owners have put their boxes back, so every keyless slot is vacant.
    /// Scan only when that costs at most two keys per newly freed slot.
    fn release(&mut self, freed: impl Iterator<Item = usize>, count: usize) {
        if count == 0 {
            return;
        }
        self.free.reserve(count);
        if count < self.keys.len().div_ceil(2) {
            self.free.extend(freed);
            self.free.sort_unstable_by(|a, b| b.cmp(a));
            return;
        }
        let expected = self.free.len() + count;
        self.free.clear();
        self.free.extend(
            (0..self.keys.len())
                .rev()
                .filter(|&slot| self.keys[slot].is_none()),
        );
        assert_eq!(
            self.free.len(),
            expected,
            "vacant keys disagree with freed slots"
        );
    }
}

/// The slot of `root`'s box, the first of `to`, or a panic naming `root`
/// and the slots there are: a subtree is put with its root's box first,
/// built again, never one that stands for a `kept` box.
fn root_slot(
    root: NodeId,
    (to, kept): (&[usize], &FxHashMap<usize, usize>),
    taken: &Taken,
) -> usize {
    if let Some(slot) = kept.get(&0) {
        panic!(
            "the subtree of {root:?} was put with a first box that stands for the kept box in \
             slot {slot}: expected its root's, built again (layout/slots_subtree.rs); reproduce \
             with `cargo xtask test`"
        );
    }
    to.first().copied().unwrap_or_else(|| {
        panic!(
            "the subtree of {root:?} was put with no box: expected its root's first; the slots \
             taken out and not yet put back are {:?} (layout/slots_subtree.rs); reproduce with \
             `cargo xtask test`",
            taken.unclaimed()
        )
    })
}

#[cfg(test)]
#[path = "slots_subtree_tests.rs"]
mod tests;
