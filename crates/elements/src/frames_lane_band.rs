//! The damage of a framed lane whose base changed or whose rows started
//! elsewhere (entry 321, slice 5): the lane's clip before and after,
//! which cuts every child's ink, so it covers whatever the children's
//! moves changed. Only where the clip alone moved, along its bottom: a
//! lane whose base changed otherwise, or that does not clip its content,
//! declines, and the frame draws whole. A band from the first started
//! row down is not used: a row's ink can reach above its top (a text
//! fringe, a shadow, an absolute child), which only reading every
//! started row's ink would bound.

use rustc_hash::FxHashMap;
use vapors_scene::Rect;

use super::LaneBase;
use crate::damage::DamageDecline;
use crate::frames::Frames;
use crate::layout::BoxRect;

/// The damage of the lanes `Frames::lane_bands` banded, and which they
/// are: the one answer to which lanes' removed children's ink the bands
/// cover (`paint_partial_damage.rs`).
#[derive(Default)]
pub(crate) struct LaneBands {
    pub(crate) rects: Vec<Rect>,
    pub(crate) containers: Vec<usize>,
}

/// A framed lane container whose base changed this update, with its base
/// before and after; `None` where it was not framed then.
pub(crate) type BaseChange = (usize, Option<LaneBase>, Option<LaneBase>);

/// The containers whose base differs between `old` and `new`, by slot.
pub(super) fn base_changes(
    old: &FxHashMap<usize, LaneBase>,
    new: &FxHashMap<usize, LaneBase>,
) -> Vec<BaseChange> {
    let mut containers: Vec<usize> = old.keys().chain(new.keys()).copied().collect();
    containers.sort_unstable();
    containers.dedup();
    let change = |container| {
        let (before, after) = (old.get(&container).copied(), new.get(&container).copied());
        (before != after).then_some((container, before, after))
    };
    containers.into_iter().filter_map(change).collect()
}

impl Frames {
    /// The device rects covering every change to the children of the
    /// framed lanes `rebased` (their base changed) and `started` (their
    /// rows started elsewhere), each lane's clip before and after; or why
    /// they cannot be known: a base that changed but in its clip's bottom
    /// or a lane framed or unframed (`FramesMoved`), a lane that clips
    /// nothing (`LanesMoved`).
    pub(crate) fn lane_bands(
        &self,
        rebased: &[BaseChange],
        started: &[(usize, usize)],
    ) -> Result<LaneBands, DamageDecline> {
        let unchanged = started
            .iter()
            .filter(|(container, _)| !rebased.iter().any(|change| change.0 == *container));
        let rebased = rebased
            .iter()
            .map(|&change| (change.0, self.rebased_band(change)));
        let started = unchanged.map(|&(container, _)| (container, self.started_band(container)));
        let mut bands = LaneBands::default();
        for (container, band) in rebased.chain(started) {
            bands.rects.extend(band?);
            bands.containers.push(container);
        }
        Ok(bands)
    }

    /// The band of a lane whose base changed: its clip before and after,
    /// when only the clip's bottom moved (`FramesMoved` otherwise).
    fn rebased_band(&self, (_, before, after): BaseChange) -> Result<Option<Rect>, DamageDecline> {
        let (Some(before), Some(after)) = (before, after) else {
            return Err(DamageDecline::FramesMoved);
        };
        if !only_the_bottom_moved(before, after) {
            return Err(DamageDecline::FramesMoved);
        }
        Ok(self.band(before, after))
    }

    /// The band of a lane whose base held and whose rows started
    /// elsewhere: its clip (`LanesMoved` when it clips nothing).
    fn started_band(&self, container: usize) -> Result<Option<Rect>, DamageDecline> {
        let base = self.lanes.bases.get(&container).copied();
        let Some(base) = base.filter(|base| base.inner.is_some()) else {
            return Err(DamageDecline::LanesMoved);
        };
        Ok(self.band(base, base))
    }

    /// The device clip a lane gives its content at `before` and at
    /// `after`, joined and grown by the pixel an ink read grows a clip
    /// by (`damage::inked`): `None` when it meets nothing of its frame.
    fn band(&self, before: LaneBase, after: LaneBase) -> Option<Rect> {
        let outer = self.at(after.parent);
        let clip = |base| self.lane_template(base, outer).device_clip;
        let band = clip(before)?.union(clip(after)?);
        (!band.is_empty()).then(|| band.grown(1.))
    }
}

/// Whether `after` is `before` with its clip's bottom alone moved: the
/// same frame, top, rounding and clip left, top and width, and a clip.
fn only_the_bottom_moved(before: LaneBase, after: LaneBase) -> bool {
    let (Some(old), Some(new)) = (before.inner, after.inner) else {
        return false;
    };
    let bottomless = |clip: BoxRect| (clip.x, clip.y, clip.width);
    let unclipped = |base: LaneBase| (base.parent, base.origin, base.rounding);
    unclipped(before) == unclipped(after) && bottomless(old) == bottomless(new)
}
