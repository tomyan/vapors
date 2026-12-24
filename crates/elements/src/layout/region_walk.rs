//! The element trees a region walks: the descendants a root's record
//! holds, and the subtrees within an element that become regions.

use vapors_dom::NodeId;

use super::Refused;
use crate::document::Document;

impl Document {
    /// The roots of the regions within `within`, in tree order: each the
    /// largest subtree a record forms for with at least one member, the
    /// rest keeping their ordinary boxes (rounded, positioned, clipping
    /// elements and the like, as the guard refuses).
    pub(crate) fn region_roots(&self, within: NodeId) -> Vec<NodeId> {
        let mut roots = Vec::new();
        let mut stack = vec![within];
        while let Some(node) = stack.pop() {
            match self.region_record(node) {
                Ok(record) if !record.members.is_empty() => roots.push(node),
                _ => stack.extend(self.element_children(node).into_iter().rev()),
            }
        }
        roots
    }

    /// `node`'s children that are elements, in order.
    fn element_children(&self, node: NodeId) -> Vec<NodeId> {
        let element = |&child: &NodeId| self.arena.get(child, "region").element().is_some();
        self.children(node).into_iter().filter(element).collect()
    }

    /// `root`'s descendant elements with boxes, in tree order; an element
    /// whose style is `display: none` is passed over with its subtree,
    /// any other without a box refuses the record (`Unplaced`).
    pub(super) fn descendant_elements(&self, root: NodeId) -> Result<Vec<NodeId>, Refused> {
        let painted = self.painted().ok_or(Refused::NotLaidOut)?;
        let mut found = Vec::new();
        let mut stack: Vec<NodeId> = self.children(root).into_iter().rev().collect();
        while let Some(node) = stack.pop() {
            if self.arena.get(node, "region").element().is_none() {
                continue;
            }
            if painted.border_box(node).is_none() {
                self.undisplayed(node)?;
                continue;
            }
            found.push(node);
            stack.extend(self.children(node).into_iter().rev());
        }
        Ok(found)
    }
}
