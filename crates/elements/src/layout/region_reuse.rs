//! Region records reused in alike subtrees (E559 P2, E606-RU, option 2
//! (A)). Alike (`alike.rs`) copies a later subtree's layout from an
//! earlier equal one; a region root's box is a leaf, so alike sees none
//! of its members and asks here whether the two roots' members are
//! alike for layout. They are when both subtrees have one shape (node
//! kinds and child counts), each element the same used style and the
//! same fixed-text and baseline-row sites, and each text the same
//! string. The guard (`region_build.rs`) has refused every member with
//! a content painter, so nothing else of a member's reaches layout.
//! A member displayed inline is refused: its run's spans name nodes,
//! which a copy would have to map. Text that differs but measures the
//! same (`alike_text.rs`) is not reused here.
//!
//! A refusal is cheap: each root's subtree is hashed once a layout
//! (`fingerprint`: shape and text), and only roots that hash alike are
//! walked (`members_alike`), which allocates nothing beyond its stack.
//!
//! A root given a copy of the earlier root's layout is not evaluated,
//! so it takes a copy of the earlier root's record, each member mapped
//! to the element at its place (`copied_record`). The debug build
//! compares every kept record with a freshly evaluated one
//! (`region_fresh_check.rs`).

use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHasher};
use vapors_dom::NodeId;

use super::RegionRecord;
use super::content::RegionContent;
use crate::layout::boxes::Source;
use crate::node::Kind;

/// Each element under `theirs` paired with the one at its place under
/// `ours`, when the two subtrees are alike for layout; none otherwise.
pub(crate) fn alike_members(
    source: &Source<'_>,
    theirs: NodeId,
    ours: NodeId,
) -> Option<FxHashMap<NodeId, NodeId>> {
    let mut pairs = FxHashMap::default();
    walk(source, (theirs, ours), |a, b| {
        pairs.insert(a, b);
    })
    .then_some(pairs)
}

/// Whether the subtrees under `theirs` and `ours` are alike for layout,
/// walked without keeping the pairs.
pub(crate) fn members_alike(source: &Source<'_>, theirs: NodeId, ours: NodeId) -> bool {
    walk(source, (theirs, ours), |_, _| {})
}

/// Walks both subtrees in tree order, each pair alike handed to `pair`;
/// false at the first pair that is not, or children counted otherwise.
fn walk(
    source: &Source<'_>,
    roots: (NodeId, NodeId),
    mut pair: impl FnMut(NodeId, NodeId),
) -> bool {
    let mut stack = vec![roots];
    while let Some((a, b)) = stack.pop() {
        if same_node(source, a, b) != Some(true) {
            return false;
        }
        pair(a, b);
        let at = stack.len();
        let (mut left, mut right) = (source.arena.each_child(a), source.arena.each_child(b));
        loop {
            match (left.next(), right.next()) {
                (Some(x), Some(y)) => stack.push((x, y)),
                (None, None) => break,
                _ => return false,
            }
        }
        stack[at..].reverse();
    }
    true
}

/// A hash of the subtree under `root`: each node's kind and child count
/// and each text's string, in tree order. Subtrees `walk` accepts hash
/// alike, so two that hash otherwise are refused without the walk.
pub(crate) fn fingerprint(source: &Source<'_>, root: NodeId) -> u64 {
    let mut hasher = FxHasher::default();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match &source.arena.get(node, "fingerprint").kind {
            Kind::Text(text) => (0u8, text).hash(&mut hasher),
            Kind::Element(_) => 1u8.hash(&mut hasher),
        }
        let at = stack.len();
        stack.extend(source.arena.each_child(node));
        (stack.len() - at).hash(&mut hasher);
        stack[at..].reverse();
    }
    hasher.finish()
}

/// Whether `a` and `b` lay out alike, themselves: `None` when either is
/// an element without a used style (a scene anchor), which is refused.
fn same_node(source: &Source<'_>, a: NodeId, b: NodeId) -> Option<bool> {
    let (left, right) = (source.arena.get(a, "reuse"), source.arena.get(b, "reuse"));
    Some(match (&left.kind, &right.kind) {
        (Kind::Text(x), Kind::Text(y)) => x == y,
        (Kind::Element(x), Kind::Element(y)) => {
            let (used_a, used_b) = (source.used.get(&a)?, source.used.get(&b)?);
            used_a == used_b
                && !used_a.inline
                && x.fixed_text_site == y.fixed_text_site
                && x.baseline_row_site == y.baseline_row_site
        }
        _ => false,
    })
}

/// A copy owed to `ours` from `theirs`, which this layout did not lay
/// out: `theirs` took no edit, so its standing record is its answer, and
/// `keep_regions` copies it once this layout's records are kept.
pub(crate) struct OwedCopy {
    pub(crate) theirs: NodeId,
    pub(crate) ours: (NodeId, usize),
    pub(crate) pairs: FxHashMap<NodeId, NodeId>,
}

/// `theirs`'s record and content for the root `ours` in `ours_slot`,
/// each member's node mapped by `pairs`; panics when one has no pair,
/// which `alike_members` made for every element.
pub(crate) fn copied_record(
    (record, content): (&RegionRecord, &RegionContent),
    (ours, ours_slot): (NodeId, usize),
    pairs: &FxHashMap<NodeId, NodeId>,
) -> (RegionRecord, RegionContent) {
    let mut copy = record.clone();
    copy.root = ours;
    copy.root_slot = ours_slot;
    for member in &mut copy.members {
        member.node = *pairs.get(&member.node).unwrap_or_else(|| {
            panic!(
                "member {:?} of {:?} has no element at its place under {ours:?}: alike_members pairs every \
                 element (layout/region_reuse.rs); reproduce with cargo nextest run -p vapors-elements layout::region::reuse",
                member.node, record.root
            )
        });
    }
    (copy, content.clone())
}
