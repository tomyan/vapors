//! The one-child block container laid out with no lane
//! (`lane_layout.rs`, `lane_or_block`): Taffy lays it out, and it is
//! counted neither as a lane nor as a decline, as the root is. A lane
//! for one child folds nothing and saves no later child a layout; it was
//! made, filled and kept for every such container, three a row in a
//! table whose cells hold their text in a span.
//!
//! What a lane of one child does give is a frame for that child when it
//! starts `FRAMED_DEPTH` or more down its scroll frame (`Lane::framing`).
//! So the lane is skipped only where a lane above frames by its count:
//! while a lane of `FRAMED_CHILDREN` or more children lays a child out,
//! every box under that child, within the same scroll frame, is counted
//! as under it (`under_many`). Such a box is placed in the frame of the
//! row it is in, near zero, where an f32 holds its fractions. A scroll
//! container starts the count again for itself and what it holds: their
//! depth is measured down its own scroll frame.

use super::lane::FRAMED_CHILDREN;
use super::tree::BoxTree;

impl BoxTree<'_> {
    /// Whether the block container in `slot` is laid out by Taffy with
    /// no lane: it has one child, holds no lane, and is under a lane of
    /// `FRAMED_CHILDREN` or more children in its scroll frame. One that
    /// holds a lane keeps it, whatever is above it now.
    ///
    /// RELAXED: whether the lane above frames its children is decided at
    /// placement (`Lane::framing`, `FrameFacts::framable`), after this,
    /// and can be decided otherwise at a later update with nothing here
    /// laid out again. Two cases lose a frame the container's own lane
    /// would have made for its child (one starting `FRAMED_DEPTH` or
    /// more down, of whole pixels, at a whole origin):
    /// (a) the lane above holds `FRAMED_CHILDREN` or more children and
    /// does not frame them (`LaneFramePixel`, `LaneFrameScrollingChild`),
    /// stops framing them at a later update, or declines after laying
    /// some or all of them out: its fill at a child, or its answer once
    /// every child is laid out (`BeforeScrollOrigin`), after which Taffy
    /// lays it out, asking each child as the lane did, and it holds no
    /// lane. (A column that declines for `Shrinks` has each row asked
    /// again at its shrunken height, with no lane filling above it, so
    /// the rows take lanes: `lane_lone_tests.rs`.) Its children are then
    /// placed in f32 scroll-frame
    /// coordinates, the relaxation declared at `Lane::framing`, and so
    /// is everything in them that no lane of its own frames; this
    /// container's child joins that: its boxes are within one f32 step
    /// at that depth of their place (4 px at 52,000,000 px, 1/128 px at
    /// 65,536 px), as a flex row's contents there already are.
    /// (b) the lane above frames, and one child of it is taller than
    /// `FRAMED_DEPTH` with this container that far down inside it: the
    /// same bound, from the depth inside that child.
    /// `tests/lane_lone_child.rs` pins both bounds. Accepted because (a)
    /// adds nothing outside a configuration already relaxed and (b)
    /// needs a single row over 65,536 px tall. Framing a one-child
    /// container at placement from its box, with no lane
    /// (fable-review/lane-design/DESIGN.md, option 3), retires this; it
    /// is due if the viewport paint work resumes or a deep row is
    /// reported imprecise.
    pub(super) fn lone_child_skips_lane(&self, slot: usize) -> bool {
        self.under_many > 0
            && self.boxes[slot].children.len() == 1
            && !self.lanes.block.contains_key(&slot)
    }

    /// `fill` run with the boxes it lays out counted as under the lane of
    /// the container in `slot`, when that lane frames by its count.
    pub(super) fn under_lane<T>(&mut self, slot: usize, fill: impl FnOnce(&mut Self) -> T) -> T {
        let many = usize::from(self.boxes[slot].children.len() >= FRAMED_CHILDREN);
        self.under_many += many;
        let filled = fill(self);
        self.under_many -= many;
        filled
    }

    /// `lay_out` run for the box in `slot` with the count started again
    /// when it is a scroll container, and put back after.
    pub(super) fn in_scroll_frame<T>(
        &mut self,
        slot: usize,
        lay_out: impl FnOnce(&mut Self) -> T,
    ) -> T {
        use taffy::Overflow::Scroll;
        let overflow = self.boxes[slot].style.overflow;
        if overflow.x != Scroll && overflow.y != Scroll {
            return lay_out(self);
        }
        let above = std::mem::take(&mut self.under_many);
        let laid = lay_out(self);
        self.under_many = above;
        laid
    }
}

#[cfg(test)]
#[path = "lane_lone_tests.rs"]
mod tests;
