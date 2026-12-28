//! Node storage. A [`NodeId`] packs a slot index (low 32 bits) and the
//! slot's generation (high 32 bits), so an id kept after its node was
//! freed is detected rather than read as whatever reused the slot.

use std::collections::VecDeque;

use vapors_dom::NodeId;

use crate::node::{Element, Node};
use walk_list::WalkList;

#[path = "arena_walk_list.rs"]
pub(crate) mod walk_list;

struct Slot {
    generation: u32,
    state: State,
}

/// What a slot holds: nothing, a node, or a node-free instance's
/// descendant, which has an id and no node (E712): its root's slot index
/// and its index in the root's template.
// A node is held inline, as `Option<Node>` held it before E712: boxing
// it would add an allocation per node; `size_of::<Slot>()` is pinned by
// the arena's tests.
#[allow(clippy::large_enum_variant)]
enum State {
    Free,
    Node(Node),
    Reserved { root: u32, index: u16 },
}

impl State {
    fn is_free(&self) -> bool {
        matches!(self, State::Free)
    }
}

/// The slots, the free list of empty ones, and, while the document
/// holds what it frees (`Document::hold_freed`), the freed nodes not yet
/// dropped; and the lists a removal walks its subtree in.
#[derive(Default)]
pub(crate) struct Arena {
    slots: Vec<Slot>,
    free: Vec<u32>,
    held: Option<VecDeque<Node>>,
    /// The reserved slots (`reserve`), counted apart from the nodes.
    reserved: usize,
    /// The ids checked by `slot_of`, for the tests that pin what a read
    /// costs.
    #[cfg(test)]
    pub(crate) lookups: std::cell::Cell<usize>,
    /// The calls of `free`, for the tests that pin a root's reserved ids
    /// freed in its call.
    #[cfg(test)]
    pub(crate) frees: std::cell::Cell<usize>,
    /// A removed subtree's nodes, for `walk_under` and `free_subtree`.
    pub(crate) walk: WalkList,
    /// `free_subtree`'s stack.
    pub(crate) stack: WalkList,
}

impl Arena {
    pub(crate) fn insert(&mut self, node: Node) -> NodeId {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.state = State::Node(node);
            return id(index, slot.generation);
        }
        let index = u32::try_from(self.slots.len()).expect("fewer than 2^32 nodes");
        // grown by doubling and kept so: at most twice the slots in use,
        // bounded slack, not a cost per element that grows with the page
        // (property 8: the mount's bytes per element are 2,314 at 1,024,
        // 4,096 and 16,384 rows, docs/perf/memory-per-element-2026-11-14.md)
        self.slots.push(Slot {
            generation: 0,
            state: State::Node(node),
        });
        id(index, 0)
    }

    /// A slot for the descendant at `index` in the template of the
    /// node-free instance rooted at `root`: an id with no node, freed
    /// with the root (`free`).
    pub(crate) fn reserve(&mut self, root: NodeId, index: u16) -> NodeId {
        let state = State::Reserved {
            root: index_of(root),
            index,
        };
        self.reserved += 1;
        if let Some(at) = self.free.pop() {
            let slot = &mut self.slots[at as usize];
            slot.state = state;
            return id(at, slot.generation);
        }
        let at = u32::try_from(self.slots.len()).expect("fewer than 2^32 nodes");
        self.slots.push(Slot {
            generation: 0,
            state,
        });
        id(at, 0)
    }

    /// Puts `node` in the reserved slot of `id`, which keeps its id: a
    /// node-free instance made ordinary in place (E712 R4). Refuses an
    /// id that is not reserved, naming it.
    pub(crate) fn fill(&mut self, id: NodeId, node: Node) {
        let (index, _) = self.slot_of(id, "fill");
        let slot = &mut self.slots[index];
        assert!(
            matches!(slot.state, State::Reserved { .. }),
            "Arena::fill: {id:?} holds a node, not a reserved descendant; only a node-free instance's reserved ids are filled (Document::make_ordinary)"
        );
        slot.state = State::Node(node);
        self.reserved -= 1;
    }

    /// The id of the node in slot `index` now; a panic when it holds none.
    pub(crate) fn id_at(&self, index: u32) -> NodeId {
        let slot = &self.slots[index as usize];
        assert!(
            matches!(slot.state, State::Node(_)),
            "slot {index} holds no node: a reserved id's root is freed with its descendants (Arena::free)"
        );
        id(index, slot.generation)
    }

    /// `id`'s element, `None` for a text or for a node-free instance's
    /// descendant (a reserved id): a template element holds class and
    /// style alone, never an interactive, semantic, media or surface tag
    /// (the compiler's `instance_judge.rs` refuses them), so it is none of
    /// the kinds an element read by kind asks after. An unknown or stale
    /// id refuses, as `get` does.
    pub(crate) fn element_of(&self, id: NodeId, call: &str) -> Option<&Element> {
        if self.reserved_of(id, call).is_some() {
            return None;
        }
        self.get(id, call).element()
    }

    /// The root's slot index and template index of a reserved id; `None`
    /// for a node's id. While any id is reserved, an unknown or stale id
    /// panics naming `call`. With none reserved it answers `None` without
    /// looking at the slot, and the caller's next read (`Arena::get`)
    /// checks `id`, so a Dom read checks its id once, as it did before
    /// reserved ids.
    #[inline]
    pub(crate) fn reserved_of(&self, id: NodeId, call: &str) -> Option<(u32, u16)> {
        if !self.any_reserved() {
            return None;
        }
        self.reserved_slot(id, call)
    }

    /// Whether any id is reserved: none is in a build without node-free
    /// instances.
    #[inline]
    pub(crate) fn any_reserved(&self) -> bool {
        self.reserved != 0
    }

    /// [`Arena::reserved_of`] once an id is reserved.
    #[inline(never)]
    fn reserved_slot(&self, id: NodeId, call: &str) -> Option<(u32, u16)> {
        let (at, _) = self.slot_of(id, call);
        match self.slots[at].state {
            State::Reserved { root, index } => Some((root, index)),
            _ => None,
        }
    }

    /// Frees the node's slot; its id is stale from now on. While holding,
    /// the node is kept to be dropped later; the slot is free at once
    /// either way, so the ids later nodes get do not depend on holding.
    pub(crate) fn free(&mut self, node: NodeId) {
        #[cfg(test)]
        self.frees.set(self.frees.get() + 1);
        let (index, _) = self.slot_of(node, "free");
        let slot = &mut self.slots[index];
        let freed = std::mem::replace(&mut slot.state, State::Free);
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(index_of(node));
        let freed = match freed {
            State::Node(freed) => freed,
            State::Reserved { .. } => {
                self.reserved -= 1;
                return;
            }
            State::Free => unreachable!("checked by slot_of"),
        };
        // a node-free root's descendants go with it, in the same removal
        for &reserved in freed.reserved_ids() {
            self.free(reserved);
        }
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
        match &self.slots[index].state {
            State::Node(node) => node,
            state => refuse_reserved(node, call, state),
        }
    }

    /// As [`Arena::get`], mutably.
    pub(crate) fn get_mut(&mut self, node: NodeId, call: &str) -> &mut Node {
        let (index, _) = self.slot_of(node, call);
        match &mut self.slots[index].state {
            State::Node(node) => node,
            state => refuse_reserved(node, call, state),
        }
    }

    /// The parent of `node`, which must hold a node: the engine's walks
    /// read it here, where the Dom read (`Document::parent`) also answers
    /// a node-free instance's reserved ids.
    #[inline]
    pub(crate) fn parent_of(&self, node: NodeId, call: &str) -> Option<NodeId> {
        self.get(node, call).parent
    }

    /// Whether `node` names a live node.
    /// The nodes in the arena: inserted and not freed.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn live(&self) -> usize {
        self.slots.len() - self.free.len() - self.reserved
    }

    /// The reserved slots held now.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn reserved(&self) -> usize {
        self.reserved
    }

    /// The bytes of one slot, and the slots in use and allocated.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn slot_bytes(&self) -> (usize, usize, usize) {
        (size_of::<Slot>(), self.slots.len(), self.slots.capacity())
    }

    pub(crate) fn contains(&self, node: NodeId) -> bool {
        self.slots
            .get(index_of(node) as usize)
            .is_some_and(|slot| slot.generation == generation_of(node) && !slot.state.is_free())
    }

    fn slot_of(&self, node: NodeId, call: &str) -> (usize, u32) {
        #[cfg(test)]
        self.lookups.set(self.lookups.get() + 1);
        assert!(
            self.contains(node),
            "{call}: node {node:?} (slot {}, generation {}) is not in the document; it was removed, or never created by it",
            index_of(node),
            generation_of(node)
        );
        (index_of(node) as usize, generation_of(node))
    }
}

/// The panic of a node read through a reserved id: an engine path that
/// meets a node-free instance's descendant names its call (E712).
fn refuse_reserved(node: NodeId, call: &str, state: &State) -> ! {
    let State::Reserved { root, index } = state else {
        unreachable!("checked by slot_of");
    };
    panic!(
        "{call}: {node:?} is the reserved id of template node {index} of the node-free instance rooted in slot \
         {root}: it has no node, so this call has no answer; a query answers it from the instance's template"
    )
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

#[cfg(test)]
#[path = "arena_tests.rs"]
mod tests;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "arena_reserved_tests.rs"]
mod reserved_tests;
