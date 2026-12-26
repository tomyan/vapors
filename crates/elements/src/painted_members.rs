//! A region member's place, read through its root's record (E559 P2
//! slice 6, decision B): a member has no box, so no entry in the paint's
//! maps; its root's record, in the regions this paint shares with the
//! kept boxes, rebuilds its border box from where the root is painted,
//! in the root's scroll frame.

use vapors_dom::NodeId;

use crate::layout::BoxRect;
use crate::painted::Painted;

/// The regions a paint reads its members through: none standing; taken,
/// released before a layout changes them; or held, shared with the kept
/// boxes as they stood at this paint.
#[derive(Default)]
pub(crate) enum SharedRegions {
    #[default]
    None,
    Taken,
    Held(std::rc::Rc<crate::layout::region::held::Regions>),
}

impl Painted {
    /// A region member's border box on the page; `None` for any other
    /// node, or when no region stands.
    pub(crate) fn member_border_box(&self, node: NodeId) -> Option<BoxRect> {
        let (root, rect, _) = self.member_place(node)?;
        Some(self.frames.rect(self.frame_of(root), rect))
    }

    /// A region member's padding box's top-left on the page.
    pub(crate) fn member_padding_origin(&self, node: NodeId) -> Option<[f32; 2]> {
        let (root, rect, border) = self.member_place(node)?;
        let origin = [rect.x + border[0], rect.y + border[1]];
        Some(self.frames.point(self.frame_of(root), origin))
    }

    /// Lets go of the regions held, so the kept boxes change them in
    /// place; a member read before they are held again panics.
    pub(crate) fn release_regions(&mut self) {
        if matches!(self.regions, SharedRegions::Held(_)) {
            self.regions = SharedRegions::Taken;
        }
    }

    /// Whether the element has a box, or is a region's member, and is
    /// `visibility: visible`, on screen or not.
    ///
    /// # Panics
    /// When read between an update's layout and its paint for a node
    /// not in the set (`painted_members.rs` `TAKEN`).
    #[must_use]
    pub fn is_visible(&self, node: NodeId) -> bool {
        self.visible.contains(&node) || self.member_visible(node)
    }

    /// Whether `node` is a member, itself `visibility: visible`, of a
    /// region standing at this paint. A painted root's part lists its
    /// visible members; a root left unpainted has no part
    /// (`paint_skip.rs`), and a member has no slot to be noted or freed
    /// by, so its answer is read from the record, which goes with the
    /// root's box.
    pub(crate) fn member_visible(&self, node: NodeId) -> bool {
        let regions = match &self.regions {
            SharedRegions::None => return false,
            SharedRegions::Taken => {
                panic!("{node:?} read while this paint's regions are taken; {TAKEN}")
            }
            SharedRegions::Held(regions) => regions,
        };
        let member = regions.member_of(node);
        member.is_some_and(|(_, record, index)| record.members[index].visible)
    }

    /// Whether `point` is over a template member of the node-free root
    /// `root` that takes the pointer (E712 proof mode; clips are not
    /// applied, so a clipped-out member refuses too); true when the
    /// root has no standing record or painted rect to tell by, so the
    /// caller refuses rather than guess.
    pub(crate) fn on_template_member(&self, root: NodeId, [x, y]: [f32; 2]) -> bool {
        let regions = match &self.regions {
            SharedRegions::None => return true,
            SharedRegions::Taken => {
                panic!("{root:?} read while this paint's regions are taken; {TAKEN}")
            }
            SharedRegions::Held(regions) => regions,
        };
        let (Some(record), Some(at)) = (regions.record(root), self.rects.get(&root)) else {
            return true;
        };
        let frame = self.frame_of(root);
        let takes = |member: &crate::layout::region::Member| {
            member.template.is_some() && member.visible && member.takes_pointer
        };
        record.members.iter().enumerate().any(|(index, member)| {
            let rect = self.frames.rect(frame, record.rect_of(index, *at));
            takes(member)
                && (rect.x..rect.x + rect.width).contains(&x)
                && (rect.y..rect.y + rect.height).contains(&y)
        })
    }

    /// The member's root, border box in the root's frame, and left and
    /// top border widths.
    fn member_place(&self, node: NodeId) -> Option<(NodeId, BoxRect, [f32; 2])> {
        let regions = match &self.regions {
            SharedRegions::None => return None,
            SharedRegions::Taken => {
                panic!("{node:?} read while this paint's regions are taken; {TAKEN}")
            }
            SharedRegions::Held(regions) => regions,
        };
        let (root, record, index) = regions.member_of(node)?;
        let at = self.rects.get(&root).unwrap_or_else(|| {
            panic!("member {node:?}'s root {root:?} stands but was not painted; {UNPAINTED}")
        });
        Some((
            root,
            record.rect_of(index, *at),
            record.members[index].border,
        ))
    }
}

/// Where a read from a paint whose regions are taken points.
const TAKEN: &str = "the last paint's regions are released before layout and held again after paint \
    (update.rs, update_paint.rs): read members from the new paint; reproduce with cargo nextest run -p \
    vapors-elements layout::region::snapshot_taken";

/// Where a standing root without a painted rect points.
const UNPAINTED: &str = "a region root's box is painted with its kept maps (kept_maps.rs put); the paint's regions \
    must be the kept boxes' (update_paint.rs); reproduce with cargo nextest run -p vapors-elements layout::region::readers_on";
