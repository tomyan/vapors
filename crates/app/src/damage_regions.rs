//! How a frame with a retained image draws (`retained_frame.rs`): in
//! full on the frame's target, in full into the image, or only the
//! paint's damage rects (`Painted::damage_since`) into it, each made a
//! whole-pixel scissor and merged with any it overlaps or touches.

use vapors_scene::{Rect, Scissor, Size};

use crate::WholeReason;

/// What a frame draws.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Draw {
    /// Everything, on the frame's own target: no image is retained.
    Direct,
    /// Everything, into the retained image, for this reason.
    Whole(WholeReason),
    /// Only these regions of the retained image, each cleared and painted
    /// again; none when nothing changed.
    Regions(Vec<Scissor>),
}

impl Draw {
    /// How the frame reports this draw in its counts.
    pub(crate) fn drew(&self) -> crate::Drew {
        match self {
            Draw::Direct => crate::Drew::Whole(WholeReason::NoBacking),
            Draw::Whole(reason) => crate::Drew::Whole(*reason),
            Draw::Regions(regions) => crate::Drew::Regions(regions.len()),
        }
    }
}

/// The share of the target's area above which the regions are drawn
/// whole instead. Provisional and unmeasured: chosen, not timed. The
/// follow-up to entry 321's damage prototype times region draws against
/// whole draws over a range of damaged areas on the same frames, and
/// that timing sets it. Either path draws the same pixels, so the value
/// changes only the frame's time.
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
        Draw::Whole(WholeReason::CutOver)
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
