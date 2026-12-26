//! Why a hinted subtree does not stand as a region (`region.rs`).

use vapors_dom::NodeId;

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
    /// The root or a member has rounded corners, which hit testing
    /// shapes per box.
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
