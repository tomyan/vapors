//! The part of a damage region an opaque quad covers, so the region's
//! clear and the quad and shadow batches painted before it are drawn
//! only in the rest (entry 321, G4). Where a quad covers is
//! `painter_cover_area.rs`.

use vapors_elements::{FrameDraw, KeptBatched, Painted};
use vapors_renderer::Target;
use vapors_scene::{Rect, Run, Scissor};

use super::ScenePainter;
use super::paint::within;
use super::runs::seen;
use area::opaque_part;

impl ScenePainter {
    /// Each of `regions`' cover on `target`, by place: what
    /// [`ScenePainter::paint_regions`] is to draw it with, and the caller
    /// to clear it with ([`Cover::cleared`]).
    pub(crate) fn covers(
        &mut self,
        target: &Target<'_>,
        painted: &Painted,
        regions: &[Scissor],
    ) -> Vec<Option<Cover>> {
        if regions.is_empty() {
            return Vec::new();
        }
        let seen = seen(&within(target, regions));
        let kept = painted.kept_batches(seen);
        self.placed(painted, seen, &kept);
        let places = &mut self.places;
        (regions.iter())
            .map(|&region| cover(region, &kept, |at| places.frame(at, painted, &kept)))
            .collect()
    }
}

/// A region's occluder: the batch that holds it, where it covers the
/// region, and the strips of the region outside that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cover {
    /// The occluder's batch: Quads and Shadows batches before it are drawn
    /// in `strips` only.
    pub(super) batch: usize,
    /// Where the occluder writes its own colour, inside the region.
    pub(super) covered: Scissor,
    /// The region outside `covered`: at most four.
    pub(super) strips: Vec<Scissor>,
}

/// The occluder of `region`: the topmost quad in paint order, outside
/// lane rows, that covers at least half of it, with `frame` giving each
/// batch's frame; `None` when no quad does.
pub(super) fn cover(
    region: Scissor,
    kept: &KeptBatched,
    mut frame: impl FnMut(usize) -> FrameDraw,
) -> Option<Cover> {
    let within = rect_of(region);
    let batches = &kept.batched.batches;
    for at in (0..batches.len()).rev() {
        let batch = &batches[at];
        let Run::Quads(quads) = &batch.run else {
            continue;
        };
        if batch.culled || kept.rows.part(at).is_some() {
            continue;
        }
        let frame = frame(at);
        let covering = (quads.iter().enumerate().rev())
            .filter_map(|(i, quad)| opaque_part(quad, batch.clips.at(i), &frame, within))
            .find(|part| 2 * area(*part) >= area(region));
        if let Some(covered) = covering {
            return Some(Cover::new(at, region, covered));
        }
    }
    None
}

impl Cover {
    fn new(batch: usize, region: Scissor, covered: Scissor) -> Self {
        Self {
            batch,
            covered,
            strips: strips(region, covered),
        }
    }

    /// The parts of `regions` to clear: a covered region's strips, else
    /// the region whole.
    pub(crate) fn cleared(regions: &[Scissor], covers: &[Option<Self>]) -> Vec<Scissor> {
        let parts = regions
            .iter()
            .zip(covers)
            .map(|(&region, cover)| match cover {
                Some(cover) => cover.strips.clone(),
                None => vec![region],
            });
        parts.flatten().collect()
    }

    /// Whether `run`, the batch at `at`, is drawn in the strips only.
    pub(super) fn hides(&self, at: usize, run: &Run) -> bool {
        at < self.batch && matches!(run, Run::Quads(_) | Run::Shadows(_))
    }
}

/// `region` outside `covered`, which lies inside it: the strips above
/// and below at full width, then those left and right of it.
pub(super) fn strips(region: Scissor, covered: Scissor) -> Vec<Scissor> {
    let (right, bottom) = (region.x + region.width, region.y + region.height);
    let (c_right, c_bottom) = (covered.x + covered.width, covered.y + covered.height);
    let pieces = [
        (region.x, region.y, region.width, covered.y - region.y),
        (region.x, c_bottom, region.width, bottom - c_bottom),
        (region.x, covered.y, covered.x - region.x, covered.height),
        (c_right, covered.y, right - c_right, covered.height),
    ];
    (pieces.into_iter())
        .filter(|&(_, _, width, height)| width > 0 && height > 0)
        .map(|(x, y, width, height)| Scissor {
            x,
            y,
            width,
            height,
        })
        .collect()
}

fn area(s: Scissor) -> u64 {
    u64::from(s.width) * u64::from(s.height)
}

#[allow(clippy::cast_precision_loss)] // target sizes are far below 2^24
fn rect_of(s: Scissor) -> Rect {
    Rect::new(
        s.x as f32,
        s.y as f32,
        (s.x + s.width) as f32,
        (s.y + s.height) as f32,
    )
}

#[path = "painter_cover_area.rs"]
mod area;

#[cfg(test)]
#[path = "painter_cover_tests.rs"]
mod tests;
