//! Node storage. A [`NodeId`] packs a slot index (low 32 bits) and the
//! slot's generation (high 32 bits), so an id kept after its node was
//! freed is detected rather than read as whatever reused the slot.

use std::collections::VecDeque;

use vapors_dom::NodeId;

use crate::node::Node;
use walk_list::WalkList;

#[path = "arena_walk_list.rs"]
pub(crate) mod walk_list;

struct Slot {
    generation: u32,
    node: Option<Node>,
}

/// The slots, the free list of empty ones, and, while the document
/// holds what it frees (`Document::hold_freed`), the freed nodes not yet
/// dropped; and the lists a removal walks its subtree in.
#[derive(Default)]
pub(crate) struct Arena {
    slots: Vec<Slot>,
    free: Vec<u32>,
    held: Option<VecDeque<Node>>,
    /// A removed subtree's nodes, for `walk_under` and `free_subtree`.
    pub(crate) walk: WalkList,
    /// `free_subtree`'s stack.
    pub(crate) stack: WalkList,
}

impl Arena {
    pub(crate) fn insert(&mut self, node: Node) -> NodeId {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.node = Some(node);
            return id(index, slot.generation);
        }
        let index = u32::try_from(self.slots.len()).expect("fewer than 2^32 nodes");
        // grown by doubling and kept so: at most twice the slots in use,
        // bounded slack, not a cost per element that grows with the page
        // (property 8: the mount's bytes per element are 2,314 at 1,024,
        // 4,096 and 16,384 rows, docs/perf/memory-per-element-2026-11-14.md)
        self.slots.push(Slot {
            generation: 0,
            node: Some(node),
        });
        id(index, 0)
    }

    /// Frees the node's slot; its id is stale from now on. While holding,
    /// the node is kept to be dropped later; the slot is free at once
    /// either way, so the ids later nodes get do not depend on holding.
    pub(crate) fn free(&mut self, node: NodeId) {
        let (index, _) = self.slot_of(node, "free");
        let slot = &mut self.slots[index];
        let freed = slot.node.take().expect("checked by slot_of");
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(index_of(node));
        if let Some(held) = self.held.as_mut() {
            held.push_back(freed);
        }
    }

    /// Whether freed nodes are held (`hold_freed`).
    pub(crate) fn holds_freed(&self) -> bool {
        self.held.is_some()
    }

    /// Turns holding freed nodes on or off; off drops what is held.
    pub(crate) fn hold_freed(&mut self, on: bool) {
        if on {
            self.held.get_or_insert_with(VecDeque::new);
        } else {
            self.held = None;
        }
    }

    /// The freed nodes held now.
    pub(crate) fn held_len(&self) -> usize {
        self.held.as_ref().map_or(0, VecDeque::len)
    }

    /// Drops up to `budget` held nodes, the first freed first; the
    /// nodes still held.
    pub(crate) fn drop_held(&mut self, budget: usize) -> usize {
        let Some(held) = self.held.as_mut() else {
            return 0;
        };
        let count = budget.min(held.len());
        held.drain(..count);
        held.len()
    }

    /// The node, or a panic naming the call and the id when it is unknown
    /// or stale: only a bug in generated code or the runtime gets here.
    pub(crate) fn get(&self, node: NodeId, call: &str) -> &Node {
        let (index, _) = self.slot_of(node, call);
        self.slots[index].node.as_ref().expect("checked by slot_of")
    }

    /// As [`Arena::get`], mutably.
    pub(crate) fn get_mut(&mut self, node: NodeId, call: &str) -> &mut Node {
        let (index, _) = self.slot_of(node, call);
        self.slots[index].node.as_mut().expect("checked by slot_of")
    }

    /// Whether `node` names a live node.
    /// The nodes in the arena: inserted and not freed.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn live(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    pub(crate) fn contains(&self, node: NodeId) -> bool {
        self.slots
            .get(index_of(node) as usize)
            .is_some_and(|slot| slot.generation == generation_of(node) && slot.node.is_some())
    }

    fn slot_of(&self, node: NodeId, call: &str) -> (usize, u32) {
        assert!(
            self.contains(node),
            "{call}: node {node:?} (slot {}, generation {}) is not in the document; it was removed, or never created by it",
            index_of(node),
            generation_of(node)
        );
        (index_of(node) as usize, generation_of(node))
    }
}

/// The slot index of a node: the key of per-node side tables.
pub(crate) fn index_of(node: NodeId) -> u32 {
    (node.0 & 0xffff_ffff) as u32
}

fn generation_of(node: NodeId) -> u32 {
    (node.0 >> 32) as u32
}

fn id(index: u32, generation: u32) -> NodeId {
    NodeId(u64::from(generation) << 32 | u64::from(index))
}
