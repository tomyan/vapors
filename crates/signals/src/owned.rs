//! What an owner holds of its child owners and nodes, and the count of
//! entries scanned to remove one, which the scaling tests read.

use std::cell::Cell;

use crate::node::OwnerId;
use crate::runtime::Runtime;

thread_local! {
    static SCANNED: Cell<u64> = const { Cell::new(0) };
}

/// Adds `entries` to the entries scanned on this thread.
pub(crate) fn note_scanned(entries: usize) {
    SCANNED.with(|scanned| scanned.set(scanned.get() + entries as u64));
}

/// The entries of owners' lists of child owners and nodes scanned on
/// this thread so far, to remove disposed ones. For tests that pin how
/// disposal scales (`tests/owner_dispose.rs`). It counts only the scans
/// that call `note_scanned`: a scan added without it goes unseen.
#[doc(hidden)]
#[must_use]
pub fn owner_entries_scanned() -> u64 {
    SCANNED.with(Cell::get)
}

/// An owner's ids of one kind, child owners or nodes, in creation order.
/// Disposing one on its own leaves its id in place, stale: an owner's
/// disposal already passes over ids the runtime no longer holds, since
/// a freed slot's next id has a new generation. Once the stale ids
/// outnumber the live, one pass removes them and keeps the order, so a
/// dispose scans about two entries on average, and the list holds at
/// most twice its live ids and one. A slot's generation wraps after 2^32
/// reuses (`node.rs`, `Arena::remove`): a stale id whose slot was reused that
/// often while it waited would read as live; that hazard is the arena's,
/// and every kept id shares it. The stale count only decides when
/// to compact: an id counted that the list no longer holds costs an
/// early pass, never a wrong disposal.
pub(crate) struct Owned<T> {
    ids: Vec<T>,
    stale: usize,
}

impl<T> Default for Owned<T> {
    fn default() -> Self {
        Owned {
            ids: Vec::new(),
            stale: 0,
        }
    }
}

impl<T: Copy> Owned<T> {
    pub(crate) fn push(&mut self, id: T) {
        self.ids.push(id);
    }

    /// The entries held, stale ones included.
    pub(crate) fn len(&self) -> usize {
        self.ids.len()
    }

    /// Every id, in creation order, stale ones included; leaves none.
    pub(crate) fn take(&mut self) -> Vec<T> {
        self.stale = 0;
        std::mem::take(&mut self.ids)
    }

    /// Notes one id disposed on its own, and removes the stale ids, by
    /// `live`, once they outnumber the live ones.
    pub(crate) fn disposed(&mut self, live: impl Fn(T) -> bool) {
        self.stale += 1;
        if self.stale * 2 <= self.ids.len() {
            return;
        }
        note_scanned(self.ids.len());
        self.ids.retain(|id| live(*id));
        self.stale = 0;
    }
}

/// Notes one of `parent`'s children disposed, the child already gone
/// from the runtime (`Owned::disposed`).
pub(crate) fn child_disposed(runtime: &mut Runtime, parent: OwnerId) {
    let owners = &mut runtime.owners;
    let Some(held) = owners.get_mut(parent.index, parent.generation) else {
        return;
    };
    let mut children = std::mem::take(&mut held.children);
    children.disposed(|child| owners.get(child.index, child.generation).is_some());
    // nothing runs between the take and here, so the parent is still held
    owners
        .get_mut(parent.index, parent.generation)
        .expect("the parent whose children were just taken")
        .children = children;
}

/// Notes one of `owner`'s nodes disposed, the node already gone from
/// the runtime (`Owned::disposed`).
pub(crate) fn node_disposed(runtime: &mut Runtime, owner: OwnerId) {
    let nodes = &runtime.nodes;
    if let Some(held) = runtime.owners.get_mut(owner.index, owner.generation) {
        held.nodes
            .disposed(|node| nodes.get(node.index, node.generation).is_some());
    }
}
