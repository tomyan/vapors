//! After a pass's layout, refuses a deferred row whose node-free
//! instance changed (restyled or made ordinary) and that the pass did
//! not build again, when the row has a box of its own (`boxed`): every
//! change to an instance marks the row or the root (`restyle_pass.rs`,
//! the inserts of `make_ordinary`), and a mark reaches a row with a box,
//! which the build then decides afresh. A row with none (under a
//! `display: none` ancestor, or detached, where a mark's owner is above
//! it or no mark is kept) is passed over: no reader reads its record
//! (`painted_rows.rs` asks for the row's own rect first), and the build
//! that gives it a box decides it afresh (`Rows::defers`), replacing the
//! record; this check refuses it at that pass's end if not.
//!
//! The check reads the instances written, not the marks it exists to
//! check: each write of an instance's compared values records its root
//! (`instance_values.rs`), and a written root whose row has no box yet
//! waits, across passes and updates, until it has one or no row holds
//! it. A deferred row's record captures its instances' values when it is
//! decided, so a record differs from its instances only after a write
//! since; the written roots therefore reach every row the whole check
//! would refuse. When more roots wait than half the rows holding
//! instances, the whole check is cheaper and runs instead. Debug builds
//! run the whole check every pass as well, and fail when the two differ
//! or when the row index differs from the records.

use rustc_hash::FxHashSet;
use vapors_dom::NodeId;

use super::Rows;
use crate::arena::Arena;

/// A deferred row holding a changed instance: the row, the instance's
/// root and what differs.
pub(in crate::layout) type Mismatch = (NodeId, NodeId, &'static str);

impl Rows {
    /// The rows with a box holding an instance changed since they were
    /// decided, found from `written`, the roots written since the last
    /// check, and those still waiting; sorted.
    pub(in crate::layout) fn written_mismatches(
        &mut self,
        arena: &Arena,
        boxed: &impl Fn(NodeId) -> bool,
        written: FxHashSet<NodeId>,
    ) -> Vec<Mismatch> {
        #[cfg(test)]
        {
            self.checks += 1;
        }
        self.waiting.extend(written);
        let mut found = if self.waiting.len() > self.instanced.len() / 2 {
            self.whole_check(arena, boxed)
        } else {
            self.narrowed_check(arena, boxed)
        };
        found.sort_unstable();
        found
    }

    /// Each waiting root's row compared, when it has a box; a root kept
    /// while its row has none.
    fn narrowed_check(&mut self, arena: &Arena, boxed: &impl Fn(NodeId) -> bool) -> Vec<Mismatch> {
        let mut found = Vec::new();
        let deferred = &self.deferred;
        #[cfg(test)]
        let compared = &mut self.compared;
        self.waiting.retain(|&root| {
            let Some(row) = deferred.holder_of(root) else {
                return false;
            };
            if !boxed(row) {
                return true;
            }
            #[cfg(test)]
            {
                *compared += 1;
            }
            let record = &deferred
                .get(row)
                .expect("the index names a deferred row")
                .record;
            if let Some(why) = record.mismatch_at(arena, root) {
                found.push((row, root, why));
            }
            false
        });
        found
    }

    /// Every row with a box holding instances compared; the waiting roots
    /// kept whose rows have none.
    fn whole_check(&mut self, arena: &Arena, boxed: &impl Fn(NodeId) -> bool) -> Vec<Mismatch> {
        #[cfg(test)]
        {
            self.whole_checks += 1;
        }
        let deferred = &self.deferred;
        let unboxed = |root: &NodeId| deferred.holder_of(*root).is_some_and(|row| !boxed(row));
        self.waiting.retain(unboxed);
        self.every_mismatch(arena, boxed)
    }

    /// Every row with a box holding instances, each changed instance it
    /// holds.
    fn every_mismatch(&self, arena: &Arena, boxed: &impl Fn(NodeId) -> bool) -> Vec<Mismatch> {
        let rows = self.instanced.iter().filter(|row| boxed(**row));
        let held = rows.filter_map(|&row| Some((row, self.deferred.get(row)?)));
        let mut found: Vec<Mismatch> = held
            .flat_map(|(row, deferred)| {
                let changed = deferred.record.mismatched(arena);
                changed.map(move |(root, why)| (row, root, why))
            })
            .collect();
        found.sort_unstable();
        found
    }

    /// Fails when `found` is not what the whole check finds, or the row
    /// index is not what the records hold: the debug builds' oracle.
    #[cfg(debug_assertions)]
    pub(in crate::layout) fn assert_agrees(
        &mut self,
        arena: &Arena,
        boxed: &impl Fn(NodeId) -> bool,
        found: &[Mismatch],
    ) {
        assert!(
            self.deferred.holds_as_records(),
            "the deferred rows' instance index differs from their records (row_defer_held.rs); \
             reproduce: cargo nextest run -p vapors-elements row_defer"
        );
        let whole = self.every_mismatch(arena, boxed);
        assert_eq!(
            found, whole,
            "the narrowed and whole checks of the deferred rows' instances disagree (narrowed, then \
             whole): a write of an instance left no record (instance_values.rs), or the index lost \
             a row (row_defer_held.rs); reproduce: cargo nextest run -p vapors-elements row_defer"
        );
        #[cfg(test)]
        {
            self.oracle_runs += 1;
        }
    }
}

/// Fails naming the first of `found`.
///
/// # Panics
/// When `found` holds one: a change to the instance left no mark, and
/// the row's record would answer for values the instance no longer has.
pub(in crate::layout) fn refuse_mismatched(found: &[Mismatch]) {
    if let Some((row, root, why)) = found.first() {
        panic!(
            "deferred row {row:?} holds node-free instance {root:?} with {why}, and neither is marked: \
             a change to the instance left no mark, so the row's record answers for old values \
             (row_defer_written.rs, restyle_pass.rs); reproduce: cargo nextest run -p vapors-elements \
             --features e712-node-free row_defer::tests::node_free"
        );
    }
}
