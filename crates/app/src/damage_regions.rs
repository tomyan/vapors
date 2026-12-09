//! How a frame with a retained backing draws (`hover_backing.rs`): in
//! full on the frame's target, in full into the backing, or only the
//! paint's damage rects (`Painted::damage_since`) into it, each made a
//! whole-pixel scissor and merged with any it overlaps or touches.

use vapors_scene::{Rect, Scissor, Size};

/// What a frame draws.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Draw {
    /// Everything, on the frame's own target: no backing is kept.
    Direct,
    /// Everything, into the backing.
    Whole,
    /// Only these regions of the backing, each cleared and painted
    /// again; none when nothing changed.
    Regions(Vec<Scissor>),
}

/// The share of the target's area above which drawing the regions is
/// taken to cost more than drawing it whole. Provisional (entry 321's
/// damage prototype): to be set from the probe's GPU times of region
/// against full draws on the same frames.
const CUT_OVER: f64 = 0.5;

/// The draw for damage `rects` on a `size` target: their regions, or
/// whole when those cover more than `CUT_OVER` of it.
pub(crate) fn of(rects: &[Rect], size: Size) -> Draw {
    let regions = merged(rects.iter().filter_map(|r| snapped(*r, size)).collect());
    let area: u64 = regions
        .iter()
        .map(|r| u64::from(r.width) * u64::from(r.height))
        .sum();
    let whole = u64::from(size.width) * u64::from(size.height);
    #[allow(clippy::cast_precision_loss)] // target areas are far below 2^52
    let over = area as f64 > CUT_OVER * whole as f64;
    if over {
        Draw::Whole
    } else {
        Draw::Regions(regions)
    }
}

/// `r` grown out to whole pixels, as a scissor cut to the target.
fn snapped(r: Rect, size: Size) -> Option<Scissor> {
    Rect::new(
        r.left.floor(),
        r.top.floor(),
        r.right.ceil(),
        r.bottom.ceil(),
    )
    .scissor(size)
}

/// `regions` with each pair that overlaps or touches made one, until
/// none does.
fn merged(mut regions: Vec<Scissor>) -> Vec<Scissor> {
    let mut i = 0;
    while i < regions.len() {
        match (i + 1..regions.len()).find(|&j| touch(regions[i], regions[j])) {
            Some(j) => {
                let other = regions.swap_remove(j);
                regions[i] = bounds(regions[i], other);
                i = 0;
            }
            None => i += 1,
        }
    }
    regions
}

/// Whether `a` and `b` share area or an edge.
fn touch(a: Scissor, b: Scissor) -> bool {
    a.x <= b.x + b.width && b.x <= a.x + a.width && a.y <= b.y + b.height && b.y <= a.y + a.height
}

/// The smallest scissor holding both.
fn bounds(a: Scissor, b: Scissor) -> Scissor {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    let right = (a.x + a.width).max(b.x + b.width);
    let bottom = (a.y + a.height).max(b.y + b.height);
    Scissor {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}

#[cfg(test)]
#[path = "damage_regions_tests.rs"]
mod tests;
