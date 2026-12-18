//! A block container or a flex column laid out by its lane
//! (`docs/plans/splice-layout.md`, section 2 (a) and (d), section 10):
//! the container's inputs settled (`lane_block.rs`, `lane_flex.rs`),
//! only the children put in, laid out again or sharing new inputs laid
//! out and their leaves put in the tree (`lane_fill.rs`), their layouts
//! written with the relative offset alone along the axis (section 11.2:
//! the start stays in the lane), and the container's answer folded
//! (`lane_kind.rs`). A container, or one of its children, the lane does
//! not lay out is handed to Taffy's algorithm, counted with the reason
//! (`LaneCounts`).

use taffy::{
    BlockContext, LayoutInput, LayoutOutput, NodeId, RunMode, compute_block_layout,
    compute_flexbox_layout,
};

use super::lane::Lane;
use super::lane_block::Settled;
use super::lane_flex::FlexSettled;
use super::lane_flex_share::FlexLane;
use super::lane_kind::LaneKind;
use super::lane_share::BlockLane;
use super::lane_view::LaneView;
use super::tree::BoxTree;
use crate::lane_decline::LaneDecline;

/// How many containers a lane laid out this layout, how many were
/// declined, the first decline, and how many times a lane asked a
/// child for its layout; and two shortcuts only a layout with lanes
/// takes: block containers answered from a shell (`block_shell.rs`),
/// for a size query or a layout, and absolute boxes placed without
/// Taffy's out-of-flow pass (`tree_oof.rs`), which runs on a layout
/// only. Losing either loses only speed, so the tests that pin their
/// wiring read these (`lay_out_tests.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LaneCounts {
    pub(crate) lanes: usize,
    pub(crate) declined: usize,
    pub(crate) decline: Option<LaneDecline>,
    pub(crate) children_asked: usize,
    pub(crate) shells_answered: usize,
    pub(crate) boxes_placed_directly: usize,
}

impl LaneCounts {
    pub(super) fn decline(&mut self, decline: LaneDecline) {
        self.declined += 1;
        self.decline = self.decline.or(Some(decline));
    }
}

impl BoxTree<'_> {
    /// The block container at `id` laid out by its lane where it
    /// qualifies, else by Taffy.
    pub(super) fn lane_or_block(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        // the root, and a one-child container under a lane that frames
        // by its count (`lane_lone.rs`, a relaxed guard declared there)
        let skips = usize::from(id) == 0 || self.lone_child_skips_lane(usize::from(id));
        if !self.lanes_enabled || skips {
            return compute_block_layout(self, id, inputs, block);
        }
        let settled = match self.qualifies(id) {
            Ok(()) => self.lane_container(id, inputs, block.is_some()),
            Err(decline) => Settled::Declined(decline),
        };
        let laid = match settled {
            // Known without its children: no lane read, none counted
            Settled::Short(output) => return output,
            Settled::Declined(decline) => Err(decline),
            Settled::Laid(container) => self.lane_answer::<BlockLane>(id, &container),
        };
        self.counted((id, inputs), laid)
            .unwrap_or_else(|| self.block_or_shell(id, inputs, block))
    }

    /// The flex container at `id` laid out by its lane where it is a
    /// column a lane lays out (`lane_flex.rs`), else by Taffy.
    pub(super) fn lane_or_flex(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        if !self.lanes_enabled {
            return compute_flexbox_layout(self, id, inputs);
        }
        let laid = match self.lane_column(id, inputs) {
            // Known without its items: no lane read, none counted
            FlexSettled::Short(output) => return output,
            FlexSettled::Declined(decline) => Err(decline),
            FlexSettled::Laid(column) => self.lane_answer::<FlexLane>(id, &column),
        };
        self.counted((id, inputs), laid)
            .unwrap_or_else(|| compute_flexbox_layout(self, id, inputs))
    }

    /// The container's answer counted as a lane's, or its decline
    /// counted: then `None`, for Taffy to lay it out. A declined layout
    /// drops the lane and any kept for it, since Taffy writes every child; a declined size
    /// query writes none, so the lane is kept as written.
    fn counted(
        &mut self,
        (id, inputs): (NodeId, LayoutInput),
        laid: Result<LayoutOutput, LaneDecline>,
    ) -> Option<LayoutOutput> {
        match laid {
            Ok(output) => {
                self.lane_counts.lanes += 1;
                Some(output)
            }
            Err(decline) => {
                self.lane_counts.decline(decline);
                if inputs.run_mode == RunMode::PerformLayout {
                    self.lanes.remove(usize::from(id), &mut self.boxes);
                    // Taffy lays every child out next, so a lane kept
                    // from a size query no longer holds their layouts
                    self.forget_aside(id);
                }
                None
            }
        }
    }

    /// Whether the container's own style lets a lane lay it out
    /// (section 4): no `align-content` but `normal` or `start`, which
    /// shift nothing. A text field is a block container whose one
    /// child is its run, laid out by a lane as by Taffy. The root
    /// (`html`, slot 0) is laid out by Taffy and not
    /// counted either way: its parent asks it nothing, `settle` lays
    /// it out again whenever anything below changed, and a lane there
    /// would save nothing; so is every container of the debug check's
    /// fresh layout (`lanes_enabled` off), which compares a lane with
    /// Taffy.
    fn qualifies(&self, id: NodeId) -> Result<(), LaneDecline> {
        use taffy::AlignContentKeyword::{Normal, Start};
        let node = &self.boxes[usize::from(id)];
        if !matches!(node.style.align_content.keyword, Normal | Start) {
            return Err(LaneDecline::AlignContent);
        }
        Ok(())
    }

    /// The container's answer from its lane, filled for this ask; a
    /// declined lane is dropped, to be made afresh next time.
    fn lane_answer<K: LaneKind>(
        &mut self,
        id: NodeId,
        c: &K::Container,
    ) -> Result<LayoutOutput, LaneDecline> {
        let slot = usize::from(id);
        let held = K::lanes(self.lanes).remove(&slot);
        let existed = held.is_some();
        // no lane is made to be dropped at its first child (`lane_unmade.rs`)
        if !existed && let Some(decline) = self.declined_unmade::<K>(slot) {
            return Err(decline);
        }
        let mut lane = held.unwrap_or_else(|| Lane::new(K::gap(c)));
        let aside = self.answers_aside(c, &lane);
        let run = if aside {
            lane.heights_unknown_after_aside_at(&K::share(c));
            self.fill_aside::<K>(slot, c)
        } else {
            // the lane a size query filled for this layout, or the
            // written one; either way none stays kept for the container
            // (no test fails if one did: `lane_aside.rs`)
            if let Some(kept) = self.take_aside(slot, c, &lane) {
                lane = kept;
            }
            self.fill(slot, c, &mut lane)
        };
        // a lane answered aside is as written, but for the height bases
        // it holds (`heights_unknown_after_aside_at`), even when the ask
        // declines;
        // one dropped puts its written children's starts back, as the
        // container's next layout may come from Taffy's cache
        if run.is_ok() || aside {
            self.lane_kept(slot, lane);
        } else {
            // a lane held, dropped: a change, which a frames' memo built on
            // it must see (one made for this ask and declined changes none)
            self.lanes.changes += u64::from(existed);
            lane.restore_starts(slot, &mut self.boxes);
        }
        K::answer(c, &run?)
    }

    fn fill<K: LaneKind>(
        &mut self,
        slot: usize,
        c: &K::Container,
        lane: &mut Lane<K>,
    ) -> Result<K::Summary, LaneDecline> {
        let share = K::share(c);
        if lane.share.as_ref() != Some(&share) {
            lane.share = Some(share);
            lane.all = true;
        }
        let heights_changed = lane.heights.replace(K::heights(c)) != Some(K::heights(c));
        self.under_lane(slot, |tree| {
            if lane.all {
                tree.fill_all(slot, c, lane)
            } else {
                tree.fill_changed(c, lane, heights_changed)
            }
        })?;
        // `under_lane` counts the box's children and `Lane::framing` the
        // lane's: a filled lane holds every child, so they are one number
        debug_assert_eq!(
            lane.handles.len(),
            self.boxes[slot].children.len(),
            "the lane of slot {slot} was filled but does not hold every child of its box"
        );
        let run = lane.tree.total();
        if K::writes(c) {
            lane.facts.top = K::top(c, &run);
            lane.written = lane.share.clone().zip(lane.heights);
            self.write_laid(slot, lane);
        }
        Ok(run)
    }
}
