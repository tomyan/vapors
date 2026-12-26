//! A region's member from today's boxes: its parent member, its place as
//! today's placement adds it, its size, padding and pointer flags.

use vapors_dom::NodeId;

use super::{Member, Mismatch, Refused, RegionRecord};
use crate::document::Document;
use crate::layout::{Key, LayoutBox};

impl Document {
    /// The member `node`'s parent is, from `members` so far; `None` when
    /// it is `root`. Refused as unresolved when it is neither: the walk
    /// puts every painted parent before its children.
    pub(super) fn parent_member(
        &self,
        node: NodeId,
        root: NodeId,
        members: &[Member],
    ) -> Result<Option<usize>, Refused> {
        let parent = self.parent(node).ok_or(Refused::Unresolved(node))?;
        if parent == root {
            return Ok(None);
        }
        let at = members.iter().position(|m| m.node == parent);
        at.map(Some).ok_or(Refused::Unresolved(node))
    }

    /// `node`, a painted element, as a member. Refused when it is painted
    /// with no box of its own (inline, in its parent's text run), placed
    /// in a lane frame other than `root`'s, or its used style is unknown.
    pub(super) fn member(
        &self,
        node: NodeId,
        root: NodeId,
        parent: Option<usize>,
    ) -> Result<Member, Refused> {
        let slot = self.slot_of(node)?;
        self.same_frame(node, root)?;
        let used = self.used_of(node).ok_or(Refused::Unresolved(node))?;
        let layout_box = &self.boxes.placed.boxes[slot];
        Ok(Member {
            node,
            slot,
            parent,
            location: self.placed_location(slot, layout_box),
            size: [layout_box.layout.size.width, layout_box.layout.size.height],
            padding: paddings(layout_box),
            border: [layout_box.layout.border.left, layout_box.layout.border.top],
            takes_pointer: used.takes_pointer,
            visible: used.visible,
            template_used: None,
        })
    }

    /// `node`'s box's slot; an element without one is inline.
    pub(super) fn slot_of(&self, node: NodeId) -> Result<usize, Refused> {
        let slots = &self.boxes.placed.slots;
        slots.of(Key::Element(node)).ok_or(Refused::Inline(node))
    }

    /// Refused as framed when `node` is painted in a frame other than
    /// `root`'s: a lane child in a frame of its own is placed there by
    /// its offset alone.
    fn same_frame(&self, node: NodeId, root: NodeId) -> Result<(), Refused> {
        let painted = self.painted().ok_or(Refused::Unresolved(node))?;
        let frame = |n: NodeId| painted.node_frames.get(&n).copied();
        if frame(node) == frame(root) {
            Ok(())
        } else {
            Err(Refused::Framed(node))
        }
    }

    /// The location today's placement adds to the parent's corner: Taffy's,
    /// with a lane child's start added back (`lane_location.rs`).
    fn placed_location(&self, slot: usize, layout_box: &LayoutBox) -> [f32; 2] {
        let location = self
            .boxes
            .placed
            .lanes
            .borrow()
            .taffy_location(slot, &layout_box.layout);
        [location.x, location.y]
    }

    /// The first of `record`'s members whose rect, rebuilt where its
    /// root is placed now (the framing rule asked, `region_framing.rs`),
    /// is not today's: the document changed after its last update. Rects
    /// alone are compared, not tree parents: a child moved under the root
    /// whose rect happens to be unchanged forms with its new parent, and
    /// its rects and hits are then today's.
    ///
    /// # Errors
    /// Not laid out, the root hidden, or a lane that would frame.
    pub(super) fn misplaced(&self, record: &RegionRecord) -> Result<Option<NodeId>, Refused> {
        let painted = self.painted().ok_or(Refused::NotLaidOut)?;
        let rebuilt = self.region_rects(record)?;
        let today = |m: &Member| painted.rects.get(&m.node).copied();
        let mut members = record.members.iter().zip(rebuilt);
        Ok(members
            .find(|(m, rect)| today(m) != Some(*rect))
            .map(|(m, _)| m.node))
    }

    /// `Ok` when each of `record`'s rects, rebuilt where its root is
    /// placed now, is today's rect for that member.
    pub(super) fn rects_check(&self, record: &RegionRecord) -> Result<(), Mismatch> {
        match self.misplaced(record) {
            Ok(None) => Ok(()),
            Ok(Some(node)) => Err(Mismatch::Member(node)),
            Err(refused) => Err(Mismatch::Refused(refused)),
        }
    }
}

/// `layout_box`'s padding widths: left, right, top, bottom.
fn paddings(layout_box: &LayoutBox) -> [f32; 4] {
    let padding = layout_box.layout.padding;
    [padding.left, padding.right, padding.top, padding.bottom]
}
