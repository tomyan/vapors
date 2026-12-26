//! Whether a lane's children can be frames of their own
//! (`docs/plans/splice-layout.md`, section 11.1): a lane frame's shift
//! past its scroll frame is the container's content origin, the lane's
//! top and the child's start, and a frame's shift is whole device
//! pixels, so every one of those must be whole at the scale. A block
//! child's start reads the margins its descendants collapse through it
//! too (`LaneKind::whole_along`). A child may hold scroll containers:
//! their frames keep only their own part and compose with the lane
//! frame on read (`frames_relative.rs`). A child that is itself a
//! scroll container is not framed
//! (`LaneFrameScrollingChild`): its lane frame and its scroll frame
//! would both be named by its slot. Relaxed until lane frames have a
//! key space of their own (`docs/plans/splice-layout.md` section 11.1,
//! the follow-up), which retires it.

use rustc_hash::FxHashSet;
use taffy::Layout;

use crate::lane_decline::LaneDecline;

/// What a lane knows of its children for framing them, kept as leaves
/// are put and children taken out.
#[derive(Debug, Default)]
pub(crate) struct FrameFacts {
    /// Children whose height or vertical margins are not whole device
    /// pixels, so some later start may not be.
    fractional: FxHashSet<usize>,
    /// Children that are scroll containers themselves.
    scrolling: FxHashSet<usize>,
    /// Where the starts are measured from in the container's border
    /// box (`LaneKind::top`), as last written.
    pub(super) top: f64,
}

impl FrameFacts {
    /// Notes the child in `slot`: whether all it adds between the
    /// starts around it is whole device pixels (`LaneKind::whole_along`),
    /// and whether it is a scroll container itself.
    pub(super) fn note(&mut self, slot: usize, whole_along: bool, scrolls: bool) {
        set(&mut self.scrolling, slot, scrolls);
        set(&mut self.fractional, slot, !whole_along);
    }

    /// Forgets the child taken out of `slot`.
    pub(super) fn forget(&mut self, slot: usize) {
        self.fractional.remove(&slot);
        self.scrolling.remove(&slot);
    }

    /// Whether the children can be frames, their gap `gap` and the
    /// container's content origin along the axis `origin`, at `scale`.
    ///
    /// # Errors
    /// A child is a scroll container (`LaneFrameScrollingChild`), or
    /// some start may not be whole (`LaneFramePixel`).
    pub(crate) fn framable(&self, gap: f64, origin: f64, scale: f32) -> Result<(), LaneDecline> {
        if !self.scrolling.is_empty() {
            return Err(LaneDecline::LaneFrameScrollingChild);
        }
        let whole_starts = self.fractional.is_empty() && whole(gap, scale);
        if !whole_starts || !whole(origin + self.top, scale) {
            return Err(LaneDecline::LaneFramePixel);
        }
        Ok(())
    }
}

/// Whether a child laid out as `layout`, whose margins collapse with no
/// other, adds only whole device pixels at `scale` between the starts
/// around it: its height and its own vertical margins.
pub(crate) fn layout_whole(layout: &Layout, scale: f32) -> bool {
    let along = [layout.size.height, layout.margin.top, layout.margin.bottom];
    along.iter().all(|&v| whole(f64::from(v), scale))
}

/// Puts `slot` in `set` or takes it out.
fn set(set: &mut FxHashSet<usize>, slot: usize, member: bool) {
    if member {
        set.insert(slot);
    } else {
        set.remove(&slot);
    }
}

/// Whether `value` CSS pixels is a whole number of device pixels at
/// `scale`, exactly: the product rounds to nothing (`mul_add` gives its
/// rounding error exactly), so a value like 0.8, not exact in binary,
/// whose product at 1.25 rounds to 1.0, is not whole. Starts summed from
/// such values are exact binary fractions, equal whatever the order.
pub(crate) fn whole(value: f64, scale: f32) -> bool {
    let scale = f64::from(scale);
    let device = value * scale;
    let exact = value.mul_add(scale, -device) == 0.0;
    device.is_finite() && exact && device.fract() == 0.0
}

#[cfg(test)]
#[path = "lane_frame_tests.rs"]
mod tests;
