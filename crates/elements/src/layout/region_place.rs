//! Where a region's members are and which one a point hits: their rects
//! rebuilt from the root's by today's placement additions, and the local
//! hit among them, given where the root is painted.

#[cfg(test)]
use vapors_dom::NodeId;

#[cfg(test)]
use super::Refused;
use super::RegionRecord;
use crate::layout::BoxRect;

/// Where a region's root is painted, as a caller takes it from the
/// ordinary boxes the root keeps; every rect here is in the root's frame.
#[cfg(test)]
pub(crate) struct RegionPlace<'a> {
    /// The root's border box (`Painted::rects`).
    pub(crate) root: BoxRect,
    /// The clip the root paints under (`Clips::own`), which is its
    /// members' too: none of them clips.
    pub(crate) clip: Option<BoxRect>,
    /// A rect in the root's frame on the page, cut to the frame's clip
    /// (`Frames::hit`).
    pub(crate) on_page: &'a dyn Fn(BoxRect) -> BoxRect,
    /// Whether the rounded clips over the root's paint step, its frame's
    /// and its label's, hold a point on the page (`Frames::round_holds`,
    /// `clip_rounded::meets_pixel`).
    pub(crate) rounded_holds: &'a dyn Fn([f32; 2]) -> bool,
    /// Whether the shared framing rule answers for the lane of a box's
    /// slot with its content at an origin along the axis
    /// (`Document::lane_frames_children`).
    pub(crate) frames_children: &'a dyn Fn(usize, f64) -> bool,
    /// A member's border radii as its style gives them, CSS px, and a
    /// rect in the root's frame on the page, uncut (`Frames::on_page`):
    /// a member's hit holds a point only inside its rounded border box.
    pub(crate) radii: &'a dyn Fn(NodeId) -> [f32; 4],
    pub(crate) uncut_on_page: &'a dyn Fn(BoxRect) -> BoxRect,
}

impl RegionRecord {
    /// Each member's border box, in tree order, rebuilt from the root's
    /// `root` by the additions today's placement makes: a parent's corner
    /// plus the member's location, so each equals today's rect exactly.
    pub(crate) fn rects(&self, root: BoxRect) -> Vec<BoxRect> {
        let mut rects: Vec<BoxRect> = Vec::with_capacity(self.members.len());
        for member in &self.members {
            let parent = member.parent.map_or(root, |at| rects[at]);
            rects.push(BoxRect {
                x: parent.x + member.location[0],
                y: parent.y + member.location[1],
                width: member.size[0],
                height: member.size[1],
            });
        }
        rects
    }

    /// The border box of the member at `index`, the root's border box
    /// `root`: as [`RegionRecord::rects`] adds it, down the member's
    /// parents from the root, so it equals that rect exactly.
    pub(crate) fn rect_of(&self, index: usize, root: BoxRect) -> BoxRect {
        let mut chain = vec![index];
        while let Some(parent) = self.members[*chain.last().expect("never empty")].parent {
            chain.push(parent);
        }
        let corner = chain.iter().rev().fold([root.x, root.y], |[x, y], &at| {
            [
                x + self.members[at].location[0],
                y + self.members[at].location[1],
            ]
        });
        let [width, height] = self.members[index].size;
        BoxRect {
            x: corner[0],
            y: corner[1],
            width,
            height,
        }
    }

    #[cfg(test)]
    /// Local hit: the topmost of the subtree's own hits under the page
    /// point `point`, the root painted at `place`; that is, the last
    /// member in tree order that is visible, takes the pointer and whose
    /// rect, cut by the root's clip and put on the page, holds the point
    /// by today's edge rule (`kept_hits::holds`), inside its own rounded
    /// border box and the rounded clips over the root. Members are in flow (layers are refused), so tree
    /// order is paint order. Anything painted after the root is the
    /// caller's to weigh, by the root's paint label.
    ///
    /// # Errors
    /// `Framable` when a lane in the region would frame its children
    /// where the root now is (`region_framing.rs`): the caller falls back
    /// to the ordinary lookup.
    pub(crate) fn local_hit(
        &self,
        point: [f32; 2],
        place: &RegionPlace<'_>,
    ) -> Result<Option<NodeId>, Refused> {
        let rects = self.rebuilt(place.root, place.frames_children)?;
        if !(place.rounded_holds)(point) {
            return Ok(None);
        }
        let holds = |rect: BoxRect| {
            let cut = crate::clip::within(place.clip, rect);
            crate::kept_hits::holds(&(place.on_page)(cut), point)
        };
        let in_shape = |node: NodeId, rect: BoxRect| {
            let radii = crate::clip_rounded::border_radii(rect, (place.radii)(node));
            crate::clip_rounded::meets_pixel((place.uncut_on_page)(rect), radii, point)
        };
        let hit = |(member, rect): &(&super::Member, BoxRect)| {
            member.visible && member.takes_pointer && holds(*rect) && in_shape(member.node, *rect)
        };
        let members = self.members.iter().zip(rects);
        Ok(members.rev().find(hit).map(|(member, _)| member.node))
    }
}
