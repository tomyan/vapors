//! Rows that change between built and deferred outside a decision: by
//! an expectation, by leaving the screen, by losing their box or their
//! place in the flow.

use taffy::{Display, Position};
use vapors_dom::NodeId;

use super::Rows;
use crate::arena::Arena;
use crate::layout::row_bound::{margins, no_inset};
use crate::style::UsedMap;

impl Rows {
    /// Whether rows are expected before this pass builds: in an
    /// update's first, when rows may be deferred.
    pub(in crate::layout::row_defer) fn expecting(&self) -> bool {
        self.first && !self.blocked
    }

    /// Notes `row` expected on screen; whether it was deferred, and so
    /// is to be marked.
    pub(in crate::layout::row_defer) fn expect(&mut self, row: NodeId) -> bool {
        self.built.insert(row);
        self.built_now(row)
    }

    /// The built rows under `list` that are not among `expected`.
    pub(in crate::layout::row_defer) fn built_under(
        &self,
        arena: &Arena,
        list: NodeId,
        expected: &[NodeId],
    ) -> Vec<NodeId> {
        let under = |row: &&NodeId| {
            arena.contains(**row) && arena.get(**row, "row_defer").parent == Some(list)
        };
        let built = self.built.iter().filter(under);
        built
            .filter(|row| !expected.contains(row))
            .copied()
            .collect()
    }

    /// Notes `row`, built, no longer needed on screen: it is asked
    /// again when its box is next built.
    pub(in crate::layout::row_defer) fn leave(&mut self, row: NodeId) {
        self.built.remove(&row);
        self.leaving.remove(&row);
        self.left.insert(row);
    }

    /// The built rows a settle found off screen, to mark before an
    /// update's first pass: each is asked again in that pass.
    pub(in crate::layout::row_defer) fn take_leaving(&mut self) -> Vec<NodeId> {
        let leaving: Vec<NodeId> = self.leaving.drain().collect();
        for row in &leaving {
            self.built.remove(row);
        }
        self.left.extend(&leaving);
        leaving
    }

    /// Whether `node` is a built row that stays one. A built row no
    /// longer in the flow where its list's rows go down the page in
    /// order stops being one: the search for the rows on screen relies
    /// on that order.
    pub(in crate::layout::row_defer) fn stays_built(
        &mut self,
        used: &UsedMap,
        node: NodeId,
    ) -> bool {
        if !self.built.contains(&node) {
            return false;
        }
        if in_order(used, node) {
            return true;
        }
        self.built.remove(&node);
        self.leaving.remove(&node);
        self.left.insert(node);
        false
    }

    /// Notes `node` built in full, by the decision: when it was a row
    /// of its list's order, the order is read again without it.
    pub(in crate::layout::row_defer) fn refused(&mut self, arena: &Arena, node: NodeId) {
        let listed = self.built_now(node) | self.left.remove(&node);
        if listed && !self.built.contains(&node) {
            self.reread_parent(arena, node);
        }
    }

    /// Forgets as rows the nodes `record` holds: a row deferred holds
    /// every node under it, and a row of a list under it, deferred or
    /// built while a container above was no list yet, is a row no more.
    /// One node is under one deferred row (`Rows::row_of`). A row
    /// forgotten so is no longer checked for its instances.
    pub(super) fn forget_under(&mut self, record: &crate::layout::row_record::RowRecord) {
        let mut any = false;
        // empty but in the node-free mode: no lookup per element then
        let instanced = !self.instanced.is_empty();
        for node in record.elements() {
            if instanced {
                self.instanced.remove(&node);
            }
            any |= self.deferred.remove(node).is_some();
            any |= self.built.remove(&node) | self.left.remove(&node) | self.leaving.remove(&node);
        }
        if any {
            self.under = None;
            self.order.all_stale(&self.lists);
        }
    }

    /// Notes `node` built with no box (`display: none`): it is no row.
    pub(crate) fn unboxed(&mut self, arena: &Arena, node: NodeId) {
        #[cfg(any(test, debug_assertions))]
        if self.checking {
            return;
        }
        let listed = self.built_now(node) | self.left.remove(&node) | self.built.remove(&node);
        if listed {
            self.leaving.remove(&node);
            self.reread_parent(arena, node);
        }
    }

    fn reread_parent(&mut self, arena: &Arena, node: NodeId) {
        if let Some(parent) = arena.get(node, "row_defer").parent {
            self.order.stale(parent);
        }
    }
}

/// Whether `node`'s box is in the flow of its parent with margins that
/// are not negative and no offset: where a list's rows are in order.
fn in_order(used: &UsedMap, node: NodeId) -> bool {
    let Some(style) = used.get(&node).map(|used| &used.layout) else {
        return false;
    };
    let placed = match style.position {
        Position::Static => true,
        Position::Relative => no_inset(style),
        _ => false,
    };
    placed && style.display != Display::None && margins(style).is_ok()
}
