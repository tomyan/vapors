//! The deferred rows, and the row holding each node-free instance their
//! records hold: the one path that changes either, so the index cannot
//! fall out of step with the records (`holds_as_records` asserts it in
//! debug builds). The check after each pass looks a written instance's
//! row up here (`row_defer_written.rs`).

use rustc_hash::FxHashMap;
use vapors_dom::NodeId;

use super::Deferred;

/// The rows built as their own box alone, by row, and the row whose
/// record holds each node-free instance, by the instance's root.
#[derive(Default)]
pub(in crate::layout) struct DeferredRows {
    rows: FxHashMap<NodeId, Deferred>,
    holder: FxHashMap<NodeId, NodeId>,
}

impl DeferredRows {
    #[cfg(test)]
    pub(in crate::layout) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(in crate::layout) fn contains_key(&self, row: NodeId) -> bool {
        self.rows.contains_key(&row)
    }

    pub(in crate::layout) fn get(&self, row: NodeId) -> Option<&Deferred> {
        self.rows.get(&row)
    }

    /// `row`, to lay out its record's places; its instances stay.
    pub(in crate::layout) fn get_mut(&mut self, row: NodeId) -> Option<&mut Deferred> {
        self.rows.get_mut(&row)
    }

    pub(in crate::layout) fn iter(&self) -> impl Iterator<Item = (&NodeId, &Deferred)> {
        self.rows.iter()
    }

    /// The deferred row whose record holds the instance at `root`.
    pub(in crate::layout) fn holder_of(&self, root: NodeId) -> Option<NodeId> {
        self.holder.get(&root).copied()
    }

    /// Defers `row` as `deferred`, replacing what it was deferred as: the
    /// old record's instances are dropped from the index by this row,
    /// then the new one's added. The replaced value.
    pub(in crate::layout) fn insert(
        &mut self,
        row: NodeId,
        deferred: Deferred,
    ) -> Option<Deferred> {
        let old = self.remove(row);
        for root in deferred.record.instance_roots() {
            self.holder.insert(root, row);
        }
        self.rows.insert(row, deferred);
        old
    }

    /// Forgets `row` as deferred, dropping from the index the instances
    /// its record holds, by this row alone (a root another row now
    /// holds stays theirs).
    pub(in crate::layout) fn remove(&mut self, row: NodeId) -> Option<Deferred> {
        let old = self.rows.remove(&row)?;
        for root in old.record.instance_roots() {
            if self.holder.get(&root) == Some(&row) {
                self.holder.remove(&root);
            }
        }
        Some(old)
    }

    /// Forgets every row.
    pub(in crate::layout) fn drain(&mut self) -> impl Iterator<Item = (NodeId, Deferred)> + '_ {
        self.holder.clear();
        self.rows.drain()
    }

    /// Whether the index is what the records hold now.
    #[cfg(debug_assertions)]
    pub(in crate::layout) fn holds_as_records(&self) -> bool {
        let mut derived = FxHashMap::default();
        for (row, deferred) in &self.rows {
            for root in deferred.record.instance_roots() {
                if derived.insert(root, *row).is_some() {
                    return false;
                }
            }
        }
        derived == self.holder
    }
}
