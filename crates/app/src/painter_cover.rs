//! The part of a damage region an opaque quad covers, so the region's
//! clear and the quad and shadow batches painted before it are drawn
//! only in the rest (entry 321, G4). Where a quad covers is
//! `painter_cover_area.rs`.

use vapors_elements::{BatchKey, FrameDraw, KeptBatched, Painted};
use vapors_renderer::Target;
use vapors_scene::{Rect, Run, Scissor};

use super::ScenePainter;
use super::paint::within;
use super::region::clipped;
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

impl ScenePainter {
    /// Where a batch is drawn in the region `target`: the strips of
    /// `cover` when it hides the batch, else the whole region. A batch
    /// held back from a region its clip on the page (`on_page`) meets
    /// counts in `draws_under_cover`.
    pub(super) fn parts_of<'t>(
        &mut self,
        target: &Target<'t>,
        cover: Option<&Cover>,
        on_page: Option<Rect>,
    ) -> Vec<Target<'t>> {
        let Some(cover) = cover else {
            return vec![*target];
        };
        if clipped(target, on_page).is_some() {
            self.counts.draws_under_cover += 1;
        }
        (cover.strips.iter())
            .map(|&strip| Target {
                scissor: Some(strip),
                ..*target
            })
            .collect()
    }
}

/// Panics unless each cover names the batch it was found in: its place
/// in `kept` holds its key. The covers and the draw each ask
/// `Painted::kept_batches` for the same view, which keeps one answer.
pub(super) fn assert_current(covers: &[Option<Cover>], kept: &KeptBatched) {
    for cover in covers.iter().flatten() {
        assert_eq!(
            kept.keys.get(cover.batch),
            Some(&cover.key),
            "a cover names batch {} with key {:?}, which the frame's batches do not hold there: \
             the covers were found in other batches than are drawn (Painted::kept_batches); \
             reproduce with `cargo xtask test`",
            cover.batch,
            cover.key
        );
    }
}

/// A region's occluder: the batch that holds it, where it covers the
/// region, and the strips of the region outside that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cover {
    /// The occluder's batch: Quads and Shadows batches before it are drawn
    /// in `strips` only.
    pub(super) batch: usize,
    /// That batch's key, which the frame's draw checks it against.
    pub(super) key: BatchKey,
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
        // a lane batch's items move by their rows' offsets, which
        // `opaque_part` does not apply; a culled batch draws nothing
        // (only surfaces are culled so, but a quad batch so marked could
        // not cover)
        if batch.culled || kept.rows.part(at).is_some() {
            continue;
        }
        let frame = frame(at);
        let covering = (quads.iter().enumerate().rev())
            .filter_map(|(i, quad)| opaque_part(quad, batch.clips.at(i), &frame, within))
            .find(|part| 2 * area(*part) >= area(region));
        if let Some(covered) = covering {
            return Some(Cover::new((at, kept.keys[at]), region, covered));
        }
    }
    None
}

impl Cover {
    fn new((batch, key): (usize, BatchKey), region: Scissor, covered: Scissor) -> Self {
        Self {
            batch,
            key,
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
        hidden_under(self.batch, at, run)
    }
}

/// Whether `run`, the batch at `at`, is hidden under an occluder in the
/// batch at `occluder`: a Quads or Shadows batch painted before it.
fn hidden_under(occluder: usize, at: usize, run: &Run) -> bool {
    at < occluder && matches!(run, Run::Quads(_) | Run::Shadows(_))
}

/// `region` outside `covered`, which lies inside it: the strips above
/// and below at full width, then those left and right of it.
pub(super) fn strips(region: Scissor, covered: Scissor) -> Vec<Scissor> {
    assert_eq!(
        region.intersect(covered),
        Some(covered),
        "the covered part {covered:?} is not inside its region {region:?}: opaque_part cuts it to \
         the region; reproduce with `cargo xtask test`"
    );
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
