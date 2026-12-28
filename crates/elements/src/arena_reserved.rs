//! The arena's reserved ids (E712): a node-free instance's descendants
//! have an id each and no node. Each is reserved when its root is
//! mounted and freed in its root's `Arena::free`.

use vapors_dom::NodeId;

use super::{Arena, Slot, State, id, index_of};
use crate::node::Node;

impl Arena {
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

    /// Frees the reserved ids `ids` of the node-free instance whose root
    /// was in slot `root`, in its root's `free`: each slot free and its
    /// generation one on, so each id is stale from now on, and the slots
    /// on the free list in `ids`' order, as freeing each in turn would
    /// leave them. Refuses an id that is stale, or whose slot holds a
    /// node or another root's reservation, naming it.
    pub(super) fn free_reserved(&mut self, root: u32, ids: &[NodeId]) {
        self.free.reserve(ids.len());
        for &reserved in ids {
            let (at, _) = self.slot_of(reserved, "free");
            let slot = &mut self.slots[at];
            if !matches!(slot.state, State::Reserved { root: of, .. } if of == root) {
                refuse_unreserved(reserved, root, &slot.state);
            }
            slot.state = State::Free;
            slot.generation = slot.generation.wrapping_add(1);
            // each id's slot, count and free-list place together, so a
            // refusal leaves the ids before it freed in full
            self.free.push(index_of(reserved));
            self.reserved -= 1;
        }
    }
}

/// The panic of a root listing `reserved`, whose slot holds `state`
/// instead of the root's reservation.
fn refuse_unreserved(reserved: NodeId, root: u32, state: &State) -> ! {
    let held = match state {
        State::Node(_) => "a node".to_owned(),
        State::Reserved { root: other, index } => {
            format!("template node {index} of the instance rooted in slot {other}")
        }
        State::Free => unreachable!("checked by slot_of"),
    };
    panic!(
        "free: {reserved:?} is a reserved id of the node-free instance rooted in slot {root}, but its \
         slot holds {held}: a reserved id leaves its slot only with its root, or when the instance is made \
         ordinary, which takes the ids from the root (Document::make_ordinary); reproduce: cargo nextest run \
         -p vapors-elements --features e712-node-free arena::reserved_tests"
    )
}

/// The panic of a node read through a reserved id: an engine path that
/// meets a node-free instance's descendant names its call (E712).
pub(super) fn refuse_reserved(node: NodeId, call: &str, state: &State) -> ! {
    let State::Reserved { root, index } = state else {
        unreachable!("checked by slot_of");
    };
    panic!(
        "{call}: {node:?} is the reserved id of template node {index} of the node-free instance rooted in slot \
         {root}: it has no node, so this call has no answer; a query answers it from the instance's template"
    )
}
