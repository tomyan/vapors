//! Whether a region's rects can be rebuilt where its root now is
//! (E595's correctness reference): on every rebuild the shared framing
//! rule (`LaneSet::framing`) is asked of the lane of the root and of
//! each member, at the origin today's placement gives it, its border
//! box's top in its frame (`placement_walk.rs` `visit`). Any answer, a
//! decline included, falls back to the ordinary boxes: the lane's
//! children would then be placed in frames of their own, or the lane is
//! counted as declining one, and the record follows neither.

use super::{Refused, RegionRecord};
use crate::document::Document;
use crate::layout::BoxRect;

impl RegionRecord {
    /// The members' rects with the root's border box at `root`, unless a
    /// lane in the region answers `frames_children(slot, origin)` for its
    /// box's slot and its content origin along the axis: then the root or
    /// member that holds that lane.
    ///
    /// # Errors
    /// `Framable` naming the first such root or member, in tree order.
    pub(crate) fn rebuilt(
        &self,
        root: BoxRect,
        frames_children: &dyn Fn(usize, f64) -> bool,
    ) -> Result<Vec<BoxRect>, Refused> {
        let rects = self.rects(root);
        let members = self.members.iter().zip(&rects);
        let lanes = members.map(|(member, rect)| (member.slot, member.node, *rect));
        let framing = std::iter::once((self.root_slot, self.root, root))
            .chain(lanes)
            .find(|&(slot, _, rect)| frames_children(slot, f64::from(rect.y)));
        framing.map_or(Ok(rects), |(_, node, _)| Err(Refused::Framable(node)))
    }
}

impl Document {
    /// Whether the shared rule answers for the lane of box `slot`, its
    /// content at `origin` along the axis, at the paint's `scale`: it
    /// would frame the lane's children or declines to.
    pub(crate) fn lane_frames_children(&self, slot: usize, origin: f64, scale: f32) -> bool {
        let lanes = self.boxes.placed.lanes.borrow();
        lanes.framing(slot, origin, scale).is_some()
    }

    /// `record`'s members' rects where its root is placed now.
    ///
    /// # Errors
    /// Not laid out, the root hidden, or a lane that would frame.
    pub(crate) fn region_rects(&self, record: &RegionRecord) -> Result<Vec<BoxRect>, Refused> {
        let painted = self.painted().ok_or(Refused::NotLaidOut)?;
        let root = *painted.rects.get(&record.root).ok_or(Refused::Hidden)?;
        let scale = painted.scale;
        record.rebuilt(root, &|slot, origin| {
            self.lane_frames_children(slot, origin, scale)
        })
    }
}
