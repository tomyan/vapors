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
    /// Whether this update's layout could meet a region root: a record
    /// stands (a root kept from an earlier update has one,
    /// `assert_regions_recorded`), or this update's box build admitted a
    /// root (its guard build, or its repeat's empty one, is held), or a
    /// root asked only its size keeps a shape for `keep_regions` to drop.
    /// When none, no box is a region's and the boxes are laid out with no
    /// evaluator, as with regions off.
    pub(crate) fn regions_possible(&self) -> bool {
        !(self.regions.is_empty() && self.guard_built.is_empty() && self.region_rows.is_empty())
    }

    /// Marks the root of each region, standing or refused, a mark is
    /// inside; the roots, whose kept layouts are not to be lent. Where
    /// only rows stand (`region_build.rs` `rows_only`), a refused root
    /// counts only if its own style could be a row's.
    ///
    /// `None`, with no mark read, while no region stands and no hinted
    /// element that could stand was ever built (`region_candidates`):
    /// then no mark has a root to find. A hinted element comes to count
    /// only by a change of its own style, which marks its box, so it is
    /// built, the guard is asked, and it is a candidate from then on.
    /// The caller keeps no kept layout for a root admitted by a build
    /// that follows `None` (`update_layout.rs` `rebuilt`).
    #[inline]
    pub(crate) fn mark_region_roots(
        &mut self,
        arena: &Arena,
        used: &crate::style::UsedMap,
    ) -> Option<NodeSet> {
        if self.regions.is_empty() && !self.region_candidates {
            return None;
        }
        if self.marks.no_nodes() {
            // nothing to walk from (an update with nothing changed)
            return Some(NodeSet::default());
        }
        Some(self.walk_marks_to_roots(arena, used))
    }

    /// The walk of `mark_region_roots`, out of line of the two exits
    /// above, which every update with nothing marked takes (E674, lead
    /// E683).
    #[inline(never)]
    fn walk_marks_to_roots(&mut self, arena: &Arena, used: &crate::style::UsedMap) -> NodeSet {
        #[cfg(test)]
        {
            self.region_mark_walks += 1;
        }
        // Where no region stands, no node is a member: the walk reads
        // no member entry.
        let standing = (!self.regions.is_empty()).then_some(&*self.regions);
        let rows_only = super::region::build::rows_only();
        // a hinted element that neither stands nor could be a row is no
        // root: a change under it is built as main builds it
        let counts = |root: NodeId| {
            !rows_only
                || standing.is_some_and(|regions| regions.record(root).is_some())
                || super::region::build::may_be_row(used, root)
        };
        // marks under one root often come together: the root just
        // seen is not looked up again, and a root is judged once
        let (mut roots, mut last) = (NodeSet::default(), None);
        for node in self.marks.nodes() {
            let root = region_root(standing, arena, node);
            if root.is_none() || root == last {
                continue;
            }
            last = root;
            roots.extend(root.filter(|root| !roots.contains(root) && counts(*root)));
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
fn region_root(standing: Option<&Regions>, arena: &Arena, node: NodeId) -> Option<NodeId> {
    let mut at = Some(node).filter(|&node| arena.contains(node));
    while let Some(node) = at {
        if let Some(root) = standing.and_then(|regions| regions.root_of(node)) {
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
