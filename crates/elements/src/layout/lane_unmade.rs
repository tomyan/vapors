//! The lane a container is not made (`lane_layout.rs`, `lane_answer`):
//! a container with no lane whose first child is out of flow. Its
//! fresh lane's fill asks that child first and is declined by its
//! style alone (`lane_block_item.rs` `justify_self`,
//! `lane_flex_item.rs` `refused`: the first thing either reads), so the
//! lane was made, emptied and dropped with nothing put in it; a table
//! row of absolutely placed cells is such a container at every ask.
//! Declining before the lane is made gives the same decline, counted
//! the same.
//!
//! Only that case is answered here. A container holding a lane takes
//! the path it took: its lane is dropped as a change and its starts put
//! back. So does one with a lane kept aside, which the fill takes or
//! drops; and one whose out-of-flow child is not its first, whose
//! earlier children its lane lays out before the decline, as before.

use super::lane_kind::LaneKind;
use super::tree::BoxTree;
use crate::lane_decline::LaneDecline;

impl BoxTree<'_> {
    /// The decline of the container in `slot`, which holds no lane,
    /// known before a lane is made for it: `OutOfFlowChild` when its
    /// first child is out of flow and no lane is kept aside for it.
    pub(super) fn declined_unmade<K: LaneKind>(&mut self, slot: usize) -> Option<LaneDecline> {
        use taffy::CoreStyle;
        if K::asides(&mut self.asides).contains_key(&slot) {
            return None;
        }
        let first = *self.boxes[slot].children.first()?;
        let out_of_flow = self.boxes[first].style.position().is_out_of_flow();
        out_of_flow.then_some(LaneDecline::OutOfFlowChild)
    }
}

#[cfg(test)]
thread_local! {
    /// How many lanes this thread has made (`Lane::new`).
    static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Notes a lane made, for the tests of the asks that must make none.
#[cfg(test)]
pub(super) fn note_made() {
    MADE.with(|made| made.set(made.get() + 1));
}

/// How many lanes this thread has made.
#[cfg(test)]
pub(super) fn lanes_made() -> usize {
    MADE.with(std::cell::Cell::get)
}

#[cfg(test)]
#[path = "lane_unmade_tests.rs"]
mod tests;
