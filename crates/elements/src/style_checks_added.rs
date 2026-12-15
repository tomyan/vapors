//! The subtrees added since the last update, for the style phase's
//! checks (`style_checks.rs`). An insert into the document records its
//! child as added (`dom_impl.rs`, `insert_before`); an insert under a
//! parent outside it records nothing, so a subtree built detached is
//! recorded once, by its root's insert. Each node is gathered once, from
//! the outermost added node above it.

use std::collections::HashSet;

use vapors_dom::NodeId;

use crate::document::Document;

impl Document {
    /// The nodes of each subtree added since the last update and still
    /// in the tree, each once: an added node below another is in that
    /// one's subtree.
    pub(super) fn added_subtrees(&self) -> Vec<NodeId> {
        let recorded = self.checks.added.iter().copied();
        let added: HashSet<NodeId> = recorded.filter(|&node| self.arena.contains(node)).collect();
        let roots = added
            .iter()
            .copied()
            .filter(|&node| self.added_root(node, &added));
        // gathered into the one list, with none made for each root
        roots.flat_map(|root| self.arena.each_under(root)).collect()
    }

    /// Whether `node` is in the tree with no ancestor in `added`: one
    /// walk up, ending at the first added ancestor or at the top.
    fn added_root(&self, node: NodeId, added: &HashSet<NodeId>) -> bool {
        let mut at = node;
        while let Some(parent) = self.parent(at) {
            if added.contains(&parent) {
                return false;
            }
            at = parent;
        }
        at == self.root()
    }
}
