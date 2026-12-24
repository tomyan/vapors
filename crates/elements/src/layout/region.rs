//! A compact region's record (experimental, private, nothing reads it
//! yet): for a subtree whose descendants need no box state of their own,
//! each descendant element's place against its parent, size and padding,
//! built from today's boxes and checked against them as it forms. Its members' rects
//! are rebuilt by the additions today's placement makes, so they equal
//! today's exactly (`region_place.rs`). A subtree with any member that
//! needs its own box state is refused, naming the member and the reason,
//! and keeps its ordinary boxes. Each rebuild first asks the shared
//! lane framing rule of every lane in the region where it now is
//! (`region_framing.rs`), and falls back on any answer.

use vapors_dom::NodeId;

#[cfg(test)]
use crate::document::Document;

#[cfg(test)]
pub(crate) use place::RegionPlace;

/// One descendant element of a region's root.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Member {
    pub(crate) node: NodeId,
    /// Its box's slot, whose lane the framing rule is asked about.
    pub(crate) slot: usize,
    /// The member that is its parent; `None` under the root.
    pub(crate) parent: Option<usize>,
    /// Where its parent's border box places it, as today's placement
    /// adds it (`placement_walk.rs` `put`).
    pub(crate) location: [f32; 2],
    /// Its border box's width and height.
    pub(crate) size: [f32; 2],
    /// Its padding widths: left, right, top, bottom.
    pub(crate) padding: [f32; 4],
    /// Its left and top border widths: where its padding box's corner is
    /// in its border box (`clip::padding_box`).
    pub(crate) border: [f32; 2],
    /// Whether it takes the pointer (`pointer-events`).
    pub(crate) takes_pointer: bool,
    /// Whether it is visible (`visibility`).
    pub(crate) visible: bool,
}

/// A region's descendant elements, in tree order, each after its parent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RegionRecord {
    /// The root and its box's slot.
    pub(crate) root: NodeId,
    pub(crate) root_slot: usize,
    pub(crate) members: Vec<Member>,
}

/// Why a subtree keeps its ordinary boxes: the root's state, or the
/// first member, in tree order, that needs box state of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the record check (tests only) makes the variants before the first layout and after edits; the build guard makes the rest"
    )
)]
pub(crate) enum Refused {
    /// The document has not been laid out, so the root's box is unknown.
    NotLaidOut,
    /// The root has no box (`display: none`).
    Hidden,
    /// A member has no box though its style is not `display: none`: the
    /// document changed after its last update, as when a child of a
    /// `display: none` parent, which has a style, is moved under the root
    /// (`region_stale_tests.rs`). An element added since has no style
    /// (`Unresolved`); one moved since with a box is `Misplaced` when its
    /// rebuilt rect is not today's.
    Unplaced(NodeId),
    /// The lane of the root or of a member would put its children in
    /// frames of their own where it is, or declines to (the shared
    /// `Lane::framing` answers): its children are not placed by the
    /// additions the record makes.
    Framable(NodeId),
    /// A member's rect rebuilt from the root's is not today's: the
    /// document changed after its last update (`region_member.rs`
    /// `misplaced`).
    Misplaced(NodeId),
    /// A member is a stacking context (positioned with a z-index, or a
    /// flex item with one) or fixed. Opacity, transform and filter are
    /// refused by the style reader before any record forms
    /// (`region_edge_tests.rs`).
    Stacking(NodeId),
    /// A member, or the root, clips or scrolls its content.
    Clips(NodeId),
    /// A member's content is painted by a box-content painter (image,
    /// svg, surface, form control).
    Painter(NodeId),
    /// A member draws an outline.
    Outline(NodeId),
    /// A member casts a box shadow, ink past its border box.
    Shadow(NodeId),
    /// A member has rounded corners, which hit testing shapes per box.
    Rounded(NodeId),
    /// A member is positioned with `z-index: auto`: it paints and hits
    /// in the enclosing stacking context's layers, after content that
    /// may follow the root.
    Layer(NodeId),
    /// A member is laid out inline in a text run, with no box of its own.
    Inline(NodeId),
    /// A member is placed in a lane frame of its own, not its root's.
    Framed(NodeId),
    /// A member's used style or place is not known.
    Unresolved(NodeId),
}

/// Where a record and today's boxes disagree (the tests' record check).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mismatch {
    /// A member's slot, parent member, place, size, paddings or flags are
    /// not today's (or, in `rects_check`, its rebuilt rect is not today's
    /// rect).
    Member(NodeId),
    /// The members are not the root's descendant elements with boxes.
    Members,
    /// The record is another root's, or its root's slot is not the one
    /// the root has now (a stale slot asks the framing rule about another
    /// box's lane).
    Root,
    /// The subtree no longer forms a region, and why.
    Refused(Refused),
}

/// The record check from today's boxes: the tests' oracle for kept records.
#[cfg(test)]
impl Document {
    /// `root`'s region record from today's boxes, or why it keeps them.
    pub(crate) fn region_record(&self, root: NodeId) -> Result<RegionRecord, Refused> {
        let painted = self.painted().ok_or(Refused::NotLaidOut)?;
        painted.border_box(root).ok_or(Refused::Hidden)?;
        self.admit_root(root)?;
        let root_slot = self.slot_of(root)?;
        let members = self.members_of(root)?;
        let record = RegionRecord {
            root,
            root_slot,
            members,
        };
        match self.misplaced(&record)? {
            Some(node) => Err(Refused::Misplaced(node)),
            None => Ok(record),
        }
    }

    /// `root`'s descendant elements with boxes as members, each admitted.
    fn members_of(&self, root: NodeId) -> Result<Vec<Member>, Refused> {
        let mut members: Vec<Member> = Vec::new();
        for node in self.descendant_elements(root)? {
            self.admit(node)?;
            let parent = self.parent_member(node, root, &members)?;
            members.push(self.member(node, root, parent)?);
        }
        Ok(members)
    }

    /// Whether `record` is the record `root` forms now, whole: its root,
    /// its root's slot, and its members, each with today's slot, parent
    /// member, place, size, paddings and flags. A fresh record's rebuilt rects are today's (formation checks
    /// them), so equal members rebuild today's rects too.
    pub(crate) fn region_check(&self, root: NodeId, record: &RegionRecord) -> Result<(), Mismatch> {
        let fresh = self.region_record(root).map_err(Mismatch::Refused)?;
        if (fresh.root, fresh.root_slot) != (record.root, record.root_slot) {
            return Err(Mismatch::Root);
        }
        let nodes = |r: &RegionRecord| r.members.iter().map(|m| m.node).collect::<Vec<_>>();
        if nodes(&fresh) != nodes(record) {
            return Err(Mismatch::Members);
        }
        let differs = fresh
            .members
            .iter()
            .zip(&record.members)
            .find(|(f, r)| f != r);
        differs.map_or(Ok(()), |(member, _)| Err(Mismatch::Member(member.node)))
    }
}

#[cfg(test)]
#[path = "region_member.rs"]
mod member;

#[path = "region_place.rs"]
mod place;

#[cfg(test)]
#[path = "region_guard.rs"]
mod guard;

#[cfg(test)]
#[path = "region_framing.rs"]
mod framing;

#[cfg(test)]
#[path = "region_walk.rs"]
mod walk;

#[path = "region_held.rs"]
pub(crate) mod held;

#[path = "region_style.rs"]
pub(crate) mod guard_style;

#[path = "region_build.rs"]
pub(crate) mod build;

#[path = "region_nested.rs"]
pub(crate) mod nested;

#[path = "region_reuse.rs"]
pub(crate) mod reuse;

#[cfg(debug_assertions)]
#[cfg(test)]
#[path = "region_fresh_check.rs"]
mod fresh_check;

#[path = "region_paint.rs"]
pub(crate) mod paint;

#[path = "region_content.rs"]
pub(crate) mod content;

#[cfg(debug_assertions)]
#[cfg(test)]
#[path = "region_build_check.rs"]
mod build_check;

#[cfg(test)]
#[path = "region_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "region_order_tests.rs"]
mod order_tests;

#[cfg(test)]
#[path = "region_fallback_tests.rs"]
mod fallback_tests;

#[cfg(test)]
#[path = "region_hit_tests.rs"]
mod hit_tests;

#[cfg(test)]
#[path = "region_edge_tests.rs"]
mod edge_tests;

#[cfg(test)]
#[path = "region_compose_tests.rs"]
mod compose_tests;

#[cfg(test)]
#[path = "region_exact_tests.rs"]
mod exact_tests;

#[cfg(test)]
#[path = "region_lanes_tests.rs"]
mod lanes_tests;

#[cfg(test)]
#[path = "region_held_tests.rs"]
mod held_tests;

#[cfg(test)]
#[path = "region_stale_tests.rs"]
mod stale_tests;

#[cfg(test)]
#[path = "region_roots_tests.rs"]
mod roots_tests;

#[cfg(test)]
#[path = "region_removed_tests.rs"]
mod removed_tests;

#[cfg(test)]
#[path = "region_hints_tests.rs"]
mod hints_tests;

#[cfg(test)]
#[path = "region_hits_on_tests.rs"]
mod hits_on_tests;

#[cfg(test)]
#[path = "region_paint_on_tests.rs"]
mod paint_on_tests;

#[cfg(test)]
#[path = "region_records_on_tests.rs"]
mod records_on_tests;

#[cfg(test)]
#[path = "region_readers_on_tests.rs"]
mod readers_on_tests;

#[cfg(test)]
#[path = "region_snapshot_tests.rs"]
mod snapshot_tests;

#[cfg(test)]
#[path = "region_snapshot_taken_tests.rs"]
mod snapshot_taken_tests;

#[cfg(test)]
#[path = "region_parity.rs"]
pub(crate) mod parity;

#[cfg(test)]
#[path = "region_edits_tests.rs"]
mod edits_tests;
#[cfg(test)]
#[path = "region_invalidate_tests.rs"]
mod invalidate_tests;

#[cfg(test)]
#[path = "region_fallback_on_tests.rs"]
mod fallback_on_tests;

#[cfg(test)]
#[path = "region_check_on_tests.rs"]
mod check_on_tests;

#[cfg(test)]
#[path = "region_alike_tests.rs"]
mod alike_tests;

#[cfg(test)]
#[path = "region_reuse_tests.rs"]
mod reuse_tests;

#[cfg(test)]
#[path = "region_reuse_walk_tests.rs"]
mod reuse_walk_tests;

#[cfg(test)]
#[cfg(test)]
#[path = "region_keep_tests.rs"]
mod keep_tests;

#[cfg(test)]
#[path = "region_reuse_bucket_tests.rs"]
mod reuse_bucket_tests;
