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
//! (under max-content and under min-content space along it), and then
//! lays it out at that width, so the same lane was made aside several
//! times over and then built once more as the written lane. The last
//! lane made aside is kept (`AsideLane`):
//!
//! - a size query made from the same share, height bases and gap is
//!   answered from its total. Those are all a child's leaf reads of
//!   its container (`lane_share.rs`, `lane_flex_share.rs`);
//! - a block lane's layout at the same share and gap takes it for the
//!   container's lane (`take_aside`), and lays out again only the
//!   children that read the height bases, which the query's differ
//!   from. That a child reading none has the same leaf and layout
//!   under other height bases is what `fill_changed` already relies on
//!   when a written lane's height bases change. A flex lane's layout
//!   does not: its items are asked with the column's height whether
//!   they read it or not (`lane_flex_child.rs`).
//!
//! The children are unchanged in either case: `answers_aside` requires
//! it of the lane that made the kept one. The kept lane is in the
//! layout's `BoxTree`, so it does not outlive the update, and is
//! dropped when another lane is made aside for its container (that
//! fill lays children out, and may decline part way), when
//! `BoxTree::clear` clears a box's cache, when its container's lane is
//! filled, and when the container is handed to Taffy. No test fails
//! without the last three within one update: a changed child already
//! keeps its lane off this path. The height bases are compared for a
//! size query and no test has two queries that differ in them: a block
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
    /// from a lane made aside: the container's lane is not touched
    /// here (`lane_answer` has it forget its height bases first).
    pub(super) fn fill_aside<K: LaneKind>(
        &mut self,
        slot: usize,
        c: &K::Container,
    ) -> Result<K::Summary, LaneDecline> {
        let heights = K::heights(c);
        if let Some(kept) = K::asides(&mut self.asides).get(&slot)
            && kept.made_from(&K::share(c), K::gap(c))
            && kept.lane.heights == Some(heights)
        {
            return Ok(kept.lane.tree.total());
        }
        // dropped before the fill, not after it: the fill lays children
        // out at this ask's share, and may decline part way, after
        // which a lane kept from another share no longer holds what is
        // below its children
        K::asides(&mut self.asides).remove(&slot);
        let mut lane = Lane::<K>::new(K::gap(c));
        lane.share = Some(K::share(c));
        lane.heights = Some(heights);
        self.under_lane(slot, |tree| tree.fill_all(slot, c, &mut lane))?;
        let total = lane.tree.total();
        K::asides(&mut self.asides).insert(slot, AsideLane { lane });
        Ok(total)
    }

    /// Drops the lane kept for the container at `id`, of either kind:
    /// the container is handed to Taffy, which lays its children out.
    /// No test reaches a kept lane here. A layout that declines after
    /// its lane is read has already taken or dropped the kept one
    /// (`take_aside`). One that declines before does so for its style,
    /// which declines every ask of the layout, so no lane was made
    /// aside for it, or for how it was asked (a width it was not
    /// given, a relative gap with no height to resolve it), and no
    /// parent is known to ask one box for its layout both ways in one
    /// layout.
    pub(super) fn forget_aside(&mut self, id: taffy::NodeId) {
        let slot = usize::from(id);
        self.asides.block.remove(&slot);
        self.asides.flex.remove(&slot);
    }

    /// The lane kept for the container in `slot`, for this ask, as `c`,
    /// to fill in place of `written`, its own: a layout of a kind whose
    /// layout may (`LaneKind::LAYOUT_TAKES_ASIDE`), at the kept lane's
    /// share and gap and not at the written one's, where `fill` would
    /// build every leaf again. The kept lane's leaves were made with
    /// the size query's height bases; `fill` finds them changed and
    /// lays out again the children that read them (`fill_changed`),
    /// as when a written lane's height bases change, and every child's
    /// layout is still pending in it to be written. Any other kept
    /// lane is dropped: the written lane is being filled.
    ///
    /// No test fails without three of these conditions, each kept so
    /// that a case not thought of goes as before: the kept lane's share
    /// (`fill` compares it again and builds every leaf if it differs),
    /// the ask being a layout (a size query off the aside path means a
    /// changed lane, for which none is kept), and the written lane not
    /// being at the share already (no size query is then answered
    /// aside, unless only the height bases differ).
    pub(super) fn take_aside<K: LaneKind>(
        &mut self,
        slot: usize,
        c: &K::Container,
        written: &Lane<K>,
    ) -> Option<Lane<K>> {
        let kept = K::asides(&mut self.asides).remove(&slot)?;
        let share = K::share(c);
        let takes = K::LAYOUT_TAKES_ASIDE && K::writes(c) && written.share.as_ref() != Some(&share);
        (takes && kept.made_from(&share, K::gap(c))).then_some(kept.lane)
    }
}

/// The lane last made aside for a container, its share and height
/// bases those of the size query it answered, every child's layout
/// pending in it.
#[derive(Debug)]
pub(crate) struct AsideLane<K: LaneKind> {
    lane: Lane<K>,
}

impl<K: LaneKind> AsideLane<K> {
    /// Whether the lane's leaves were made with `share` and `gap`.
    fn made_from(&self, share: &K::Share, gap: f64) -> bool {
        self.lane.made_with(share, gap)
    }
}

/// The lanes kept in one layout, by the container's slot, a map per
/// kind.
#[derive(Debug, Default)]
pub(crate) struct Asides {
    pub(super) block: FxHashMap<usize, AsideLane<BlockLane>>,
    pub(super) flex: FxHashMap<usize, AsideLane<FlexLane>>,
}

impl Asides {
    /// Drops every kept lane: a box's cache was cleared, and any
    /// container above it may answer otherwise.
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

#[cfg(test)]
#[path = "lane_aside_taken_tests.rs"]
mod taken_tests;

#[cfg(test)]
#[path = "lane_aside_readers_tests.rs"]
mod readers_tests;
