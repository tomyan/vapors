//! Why the order splice declined a shape change (`order_splice.rs`),
//! so a test can pin the condition it names: every decline walks the
//! whole tree, which is the same whichever condition fired.

/// The condition that made the kept paint order be walked afresh in
/// place of spliced (`UpdateCounts::splice_decline`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpliceDecline {
    /// A kept box's stacking changed (it gained or lost a z-index,
    /// position or scroll).
    Restacked,
    /// A freed box had a stacking other than the default.
    FreedStacked,
    /// The change reshaped no slot's children. (Before entry 321 the
    /// splice took one reshaped slot only, hence the name.)
    NotOneOwner,
    /// A box left the slot's children and still holds a box (it moved
    /// to another parent).
    Moved,
    /// The kept children are not in their old order.
    Reordered,
    /// An inserted box has a stacking other than the default.
    InsertedStacked,
    /// An inserted box already has a place in the kept order (a box
    /// moved out of a removed row keeps its slot).
    InsertedHasPlace,
    /// The previous kept sibling holds a scroll container in flow, whose
    /// thumb's place is not read.
    ScrollInPreviousSibling,
    /// The owner's kept children are all out of flow.
    OnlyOutOfFlowKept,
    /// An inserted box positioned with `z-index: auto` has no kept
    /// sibling after it that is a layer of the same context (positioned,
    /// `z-index` auto or 0) with only boxes put in between, and no layer
    /// before it within its parent whose end is known: a kept sibling
    /// before it is stacked or holds a stacked box, its parent is
    /// neither an auto layer nor a stacking context's root (it is in
    /// flow, or a positioned scroll container with `z-index: auto`) with
    /// nothing positioned before it, or a kept scroll
    /// container's thumb lies in the run it would follow. So its place
    /// in tree order is not known without walking.
    LayerUnanchored,
    /// An inserted absolutely positioned box with `z-index: auto` is
    /// held by a containing block other than its parent.
    LayerNotHeld,
    /// Two reshaped slots put steps in at one place in the kept order,
    /// so their order there is not known without walking.
    OwnersShareAPlace,
    /// A freed box positioned with `z-index: auto`, or a box freed with
    /// it, has a kept scroll container's thumb in the run of thumbs right
    /// after one of its steps, and where a walk puts that thumb is not
    /// known from the kept order: no box is left inside its container, or
    /// the last one paints below the flow. Otherwise the splice puts the
    /// thumb back.
    FreedBeforeThumb,
}
