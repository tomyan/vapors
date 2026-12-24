//! Where the a11y mirror finds a region member placed (E559 P2 slice 6):
//! a member has no box, so no slot in the placement chain; it is placed
//! in each member above it in its root's record, then in its root, whose
//! slot continues the chain (`a11y_mirror_bounds.rs`). Outside test
//! builds no region stands, and both answers are `None`.

use vapors_dom::NodeId;

use crate::document::Document;

impl Document {
    /// When `parent` is a region member: whether `node` is a member
    /// below it in the same region. `None` when `parent` is no member.
    #[cfg(test)]
    pub(crate) fn ax_member_placed_in(&self, node: NodeId, parent: NodeId) -> Option<bool> {
        let regions = &self.boxes.regions;
        let (root, record, target) = regions.member_of(parent)?;
        let Some((_, _, mut at)) = regions.member_of(node).filter(|&(r, _, _)| r == root) else {
            return Some(false);
        };
        while let Some(above) = record.members[at].parent {
            if above == target {
                return Some(true);
            }
            at = above;
        }
        Some(false)
    }

    /// When `node` is a region member: its root's slot, the first slot
    /// it is placed in; a panic naming the fix when the root has none.
    #[cfg(test)]
    pub(crate) fn ax_member_root_slot(&self, node: NodeId) -> Option<usize> {
        let root = self.boxes.regions.root_of(node)?;
        let slot = self.boxes.slot_of(root);
        Some(slot.unwrap_or_else(|| {
            panic!(
                "member {node:?}'s root {root:?} has no box; {}",
                crate::layout::region::held::LOST
            )
        }))
    }

    #[cfg(not(test))]
    #[expect(clippy::unused_self, reason = "no region stands outside test builds")]
    pub(crate) fn ax_member_placed_in(&self, _: NodeId, _: NodeId) -> Option<bool> {
        None
    }

    #[cfg(not(test))]
    #[expect(clippy::unused_self, reason = "no region stands outside test builds")]
    pub(crate) fn ax_member_root_slot(&self, _: NodeId) -> Option<usize> {
        None
    }
}
