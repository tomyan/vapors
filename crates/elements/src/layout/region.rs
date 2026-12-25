//! A compact region's record (E559 P2; the layout path keeps one per
//! region root the compiler hinted and the build guard admitted): for a subtree whose descendants need no box state of their own,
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
    /// The root is not a row in the row program's form
    /// (`region_row_form.rs`): the only regions production lays out.
    NotARow(NodeId),
}

#[cfg(test)]
#[path = "region_check.rs"]
mod check;
#[cfg(test)]
pub(crate) use check::Mismatch;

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

#[path = "region_row.rs"]
pub(crate) mod row;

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

#[path = "region_repeat.rs"]
pub(crate) mod repeat;

#[cfg(test)]
#[path = "region_repeat_tests.rs"]
mod repeat_tests;

#[cfg(test)]
#[path = "region_marks_walk_tests.rs"]
mod marks_walk_tests;

#[cfg(test)]
#[path = "region_member_asks_tests.rs"]
mod member_asks_tests;

#[cfg(test)]
#[path = "region_member_work_tests.rs"]
mod member_work_tests;

#[cfg(test)]
#[path = "region_shift_tests.rs"]
mod shift_tests;

#[cfg(test)]
#[path = "region_selection_tests.rs"]
mod selection_tests;

#[cfg(test)]
#[path = "region_row_tests.rs"]
mod row_tests;

#[cfg(test)]
#[path = "region_row_kept_tests.rs"]
mod row_kept_tests;

#[cfg(test)]
#[path = "region_row_runs_tests.rs"]
mod row_runs_tests;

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
#[path = "region_gone_tests.rs"]
mod gone_tests;
#[cfg(test)]
#[path = "region_lanes_off_tests.rs"]
mod lanes_off_tests;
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
