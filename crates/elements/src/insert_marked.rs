//! The one attached insert path (`Dom::insert_before`, and a row's
//! members as `make_ordinary` inserts them): placed, recorded as added,
//! its boxes noted, and either the restyle it implies marked or, for a
//! row's members seeded with their instance's styles
//! (`instance_seed.rs`), none.

use vapors_dom::NodeId;

use crate::document::Document;

/// What an insert marks to restyle.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InsertMarks {
    /// What any insert restyles (`mark_inserted`).
    Restyle,
    /// Nothing of the inserted subtree, which holds its kept styles
    /// already: a row's member, new, seeded from its instance, its bound
    /// class and style texts written unmarked too (`dom_write.rs`). The
    /// restyle is still narrowed, so debug builds compare the whole kept
    /// styling with a fresh restyle (`restyle_check.rs`).
    Seeded,
}

impl Document {
    /// Places `child` under `parent` before `before`, recording what the
    /// insert changes and marking what `marks` says.
    pub(crate) fn insert_marked(
        &mut self,
        parent: NodeId,
        child: NodeId,
        before: Option<NodeId>,
        marks: InsertMarks,
    ) {
        // A new node put under a parent outside the document is only placed: nothing in a
        // detached tree is styled, laid out, painted or mirrored. When its top goes into the
        // document, that insert records it as added (its subtree is gathered from it,
        // `style_checks_added.rs`), marks it and its subtree restyled, and notes it inserted,
        // so its boxes are built with their descendants.
        if self.parent(child).is_none() && !self.attached(parent) {
            self.arena.place("insert_before", parent, child, before);
            return;
        }
        self.note_replaced(child);
        let old = self.parent(child);
        if let Some(old) = old {
            self.boxes.note_removed(&self.arena, old, child);
            self.mark_moved_out(old, child, parent);
        }
        self.arena.place("insert_before", parent, child, before);
        self.checks.added.push(child);
        self.boxes.note_inserted(parent, child);
        match marks {
            InsertMarks::Restyle => self.mark_inserted(old, parent, child),
            InsertMarks::Seeded => self.mark_seeded(old),
        }
    }

    /// A seeded member's insert: new, so no old parent; removals' marks
    /// first, as any insert takes them (`mark_children_changed`); the
    /// restyle narrowed.
    fn mark_seeded(&mut self, old: Option<NodeId>) {
        assert!(
            old.is_none(),
            "a seeded member is new: it has no parent to leave (instance_seed.rs)"
        );
        self.mark_removed_runs();
        self.dirty.narrowed = true;
    }
}
