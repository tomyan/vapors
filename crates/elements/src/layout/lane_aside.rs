//! Size queries a lane answers aside (`docs/plans/splice-layout.md`,
//! section 11.2): a lane's starts must stay those its children's
//! layouts were written with, which its lane frames read, because Taffy
//! may serve the container's next layout from its cache and write
//! nothing. A size query with another share or other height bases than
//! the last write, on a lane nothing else changed, is answered from a
//! lane made aside and dropped, O(children). A size query on a lane
//! with changes is answered by the lane itself: its container is laid
//! out again before the update ends, which writes the children and
//! settles the leaves again.
//!
//! A flex column asks an item its height several times with one width
//! (under max-content and under min-content space along it), so the
//! same lane was made aside several times over. The total of the last
//! lane made aside is kept, with what it was made from (`AsideTotal`),
//! and a query made from the same is answered from it. What a total is
//! made from is the share, the height bases and the gap, which are all
//! a child's leaf reads of its container (`lane_share.rs`,
//! `lane_flex_share.rs`), and the children, which `answers_aside`
//! requires unchanged. The total is kept in the layout's `BoxTree`, so
//! it does not outlive the update, and is dropped when `BoxTree::clear`
//! clears a box's cache or its container's lane is filled
//! (`forget_aside`). No test fails without those two drops: a changed
//! child already keeps its lane off this path. The height bases are in
//! the key and no test has two queries that differ in them: a block
//! lane's are unknown in every size query.

use rustc_hash::FxHashMap;

use super::lane::Lane;
use super::lane_fill::again;
use super::lane_flex_share::FlexLane;
use super::lane_kind::LaneKind;
use super::lane_share::BlockLane;
use super::tree::BoxTree;
use crate::lane_decline::LaneDecline;

impl BoxTree<'_> {
    /// Whether this ask of `lane`'s container, as `c`, is a size query
    /// to answer aside: the lane was written, with another share or
    /// other height bases, and nothing in it changed since.
    pub(super) fn answers_aside<K: LaneKind>(&self, c: &K::Container, lane: &Lane<K>) -> bool {
        let Some((share, heights)) = lane.written_bases().filter(|_| !K::writes(c)) else {
            return false;
        };
        let rebased = *heights != K::heights(c) || *share != K::share(c);
        rebased && lane.inserted.is_empty() && again(&self.stale, &lane.handles, None).is_empty()
    }

    /// The run of the children of the container in `slot`, as `c`,
    /// from a lane made aside: the container's lane is not touched.
    pub(super) fn fill_aside<K: LaneKind>(
        &mut self,
        slot: usize,
        c: &K::Container,
    ) -> Result<K::Summary, LaneDecline> {
        let from = (K::share(c), K::heights(c), K::gap(c));
        if let Some(kept) = K::asides(&mut self.asides).get(&slot)
            && kept.from == from
        {
            return Ok(kept.total);
        }
        let mut aside = Lane::<K>::new(K::gap(c));
        aside.share = Some(K::share(c));
        aside.heights = Some(K::heights(c));
        self.fill_all(slot, c, &mut aside)?;
        let total = aside.tree.total();
        K::asides(&mut self.asides).insert(slot, AsideTotal { from, total });
        Ok(total)
    }

    /// Drops the total kept for the container in `slot`, whose lane is
    /// being filled: a defence, as its call says, not a need.
    pub(super) fn forget_aside<K: LaneKind>(&mut self, slot: usize) {
        K::asides(&mut self.asides).remove(&slot);
    }
}

/// The total of the lane last made aside for a container, and what it
/// was made from: the share, the height bases and the gap.
#[derive(Debug)]
pub(crate) struct AsideTotal<K: LaneKind> {
    from: (K::Share, K::Heights, f64),
    total: K::Summary,
}

/// The totals kept in one layout, by the container's slot, a map per
/// kind.
#[derive(Debug, Default)]
pub(crate) struct Asides {
    pub(super) block: FxHashMap<usize, AsideTotal<BlockLane>>,
    pub(super) flex: FxHashMap<usize, AsideTotal<FlexLane>>,
}

impl Asides {
    /// Drops every total: a box's cache was cleared, and any container
    /// above it may answer otherwise.
    pub(super) fn clear(&mut self) {
        self.block.clear();
        self.flex.clear();
    }
}

#[cfg(test)]
#[path = "lane_aside_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "lane_aside_total_tests.rs"]
mod total_tests;
