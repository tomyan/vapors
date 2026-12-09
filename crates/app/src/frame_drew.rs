//! How an [`ElementsApp`](crate::ElementsApp)'s last frame drew, in its
//! [`FrameCounts`](crate::FrameCounts).

/// How a frame drew: only some regions of the kept image of the last
/// frame, or everything and why.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Drew {
    /// Not reported: before the first frame, and in a [`ScenePainter`]'s
    /// own counts, whose caller decides how a frame draws.
    ///
    /// [`ScenePainter`]: crate::ScenePainter
    #[default]
    Unreported,
    /// Only this many regions of the kept image, each cleared and
    /// painted again; 0 when nothing changed.
    Regions(usize),
    /// Everything, for this reason.
    Whole(WholeReason),
}

/// Why a frame drew everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WholeReason {
    /// The target keeps no image of the last frame: it is multisampled,
    /// cannot be copied into, or a tooltip shows.
    NoBacking,
    /// The paint's damage since the kept image is not known: the first
    /// frame with the image, or the paint declined (its reason is in
    /// `UpdateCounts::damage_decline`).
    DamageUnknown,
    /// The damage is known but its regions cover more of the target than
    /// `CUT_OVER` (`damage_regions.rs`).
    CutOver,
}
