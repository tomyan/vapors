//! The evaluator's side of record reuse (E606-RU, `region_reuse.rs`):
//! whether two roots' members are alike, each root's fingerprint
//! hashed once a layout, and the copies owed at the layout's end.

use vapors_dom::NodeId;

use super::NestedBoxes;

impl NestedBoxes<'_> {
    /// Whether `theirs`'s and `ours`'s members are alike: refused at once
    /// when reuse is off or their fingerprints differ, walked otherwise.
    pub(super) fn members_alike(&mut self, theirs: NodeId, ours: NodeId) -> bool {
        let node_free =
            |root| crate::layout::boxes::instance::node_free(self.source, root).is_some();
        // a node-free root's members are its record's, read from no node
        // (E712 proof mode): never another root's
        if !self.reuse || node_free(theirs) || node_free(ours) {
            return false;
        }
        self.counts.comparisons += 1;
        if self.fingerprint(theirs) != self.fingerprint(ours) {
            return false;
        }
        self.counts.member_walks += 1;
        super::super::reuse::members_alike(self.source, theirs, ours)
    }

    /// Gives each root that took an alike root's answers and was not laid
    /// out after all a copy of that root's record, in the order they
    /// were copied, so a root copied from a copy finds its record made.
    /// A root this layout did not lay out has no record here: its copy
    /// is owed, made from its standing record by `keep_regions`.
    pub(crate) fn finish_copies(&mut self) {
        for (theirs, ours) in std::mem::take(&mut self.copies) {
            if self.records.contains_key(&ours.0) {
                continue;
            }
            let pairs = super::super::reuse::alike_members(self.source, theirs, ours.0)
                .expect("alike when copied, and nothing changes during a layout");
            let kept = (self.records.get(&theirs), self.contents.get(&theirs));
            let (Some(record), Some(content)) = kept else {
                self.owed.push(super::super::reuse::OwedCopy {
                    theirs,
                    ours,
                    pairs,
                });
                continue;
            };
            let (record, content) =
                super::super::reuse::copied_record((record, content), ours, &pairs);
            self.records.insert(ours.0, record);
            self.contents.insert(ours.0, content);
            self.counts.copies += 1;
        }
    }
}

impl NestedBoxes<'_> {
    /// `root`'s fingerprint, hashed once a layout.
    pub(super) fn fingerprint(&mut self, root: NodeId) -> u64 {
        if self.fingerprints_collide {
            return 0;
        }
        let source = self.source;
        *self
            .fingerprints
            .entry(root)
            .or_insert_with(|| super::super::reuse::fingerprint(source, root))
    }
}
