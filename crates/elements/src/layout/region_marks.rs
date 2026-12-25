//! A change at or under a region member, or to its style, is a change
//! to its region root (E606-R18): the root's box is marked, so the next
//! update builds the root's subtree in full and the main tree's splice
//! never walks under it (a box mark covers the marks inside), and the
//! root's
//! kept layout is not lent to its new box, so this update's layout
//! evaluates the region afresh and `keep_regions` replaces its record,
//! content and member entries.

use vapors_dom::NodeId;

use super::keep::KeptBoxes;
use super::region::held::Regions;
use crate::arena::Arena;
use crate::node_map::NodeSet;

impl KeptBoxes {
    /// Marks the root of each region, standing or refused, a mark is
    /// inside; the roots, whose kept layouts are not to be lent. Where
    /// only rows stand (`region_build.rs` `rows_only`), a refused root
    /// counts only if its own style could be a row's.
    pub(crate) fn mark_region_roots(
        &mut self,
        arena: &Arena,
        used: &crate::style::UsedMap,
    ) -> NodeSet {
        let mut roots: NodeSet = self
            .marks
            .nodes()
            .filter_map(|node| region_root(&self.regions, arena, node))
            .collect();
        if super::region::build::rows_only() {
            // a hinted element that neither stands nor could be a row is
            // no root: a change under it is built as main builds it
            let regions = &self.regions;
            roots.retain(|root| {
                regions.record(*root).is_some() || super::region::build::may_be_row(used, *root)
            });
        }
        for &root in &roots {
            self.marks.mark(root);
        }
        roots
    }
}

/// The root of the region `node` is in or under, or that `node` is: the
/// first member's root or hinted element walking up (every standing
/// root is hinted). A hinted element that does not stand as a region
/// (the guard refused it last build) is a root too, so the guard is
/// asked again (slice 7).
/// The walk goes to the document root when `node` is in no region.
fn region_root(regions: &Regions, arena: &Arena, node: NodeId) -> Option<NodeId> {
    let mut at = Some(node).filter(|&node| arena.contains(node));
    while let Some(node) = at {
        if let Some(root) = regions.root_of(node) {
            return Some(root);
        }
        let entry = arena.get(node, "region root");
        let hinted = entry.element().is_some_and(|element| element.region_hint);
        if hinted {
            return Some(node);
        }
        at = entry.parent;
    }
    None
}
