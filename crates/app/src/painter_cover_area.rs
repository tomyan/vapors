//! Where a quad writes its own colour on the target, whatever lies
//! under it (`painter_cover.rs`, entry 321 G4): on every pixel whose
//! square lies inside its fill and inside its clips, when its
//! background's alpha is 1. There the quad shader's coverage terms are
//! exactly 1 (an edge at least half a pixel from the pixel's centre, no
//! rounded corner reaching it, and no border, whose mix this part keeps
//! clear of), and the pipeline's alpha blend writes the source alone.

use vapors_elements::FrameDraw;
use vapors_scene::{Clip, Quad, Rect, Scissor};

/// The whole pixels of `within` where `quad`, under its item `clip`, in
/// `frame`, writes its own colour; `None` for none, for a quad whose
/// background is not opaque, and for one with an edge, border, radius,
/// shift or clip that is not finite (`f32::max` and `min` would drop a
/// NaN, so it is refused before any is cut).
#[allow(clippy::float_cmp)] // exact: only an alpha of exactly 1 writes the source alone
pub(in crate::painter) fn opaque_part(
    quad: &Quad,
    clip: Option<Clip>,
    frame: &FrameDraw,
    within: Rect,
) -> Option<Scissor> {
    if quad.background.a != 1.0 || !finite(quad, clip, frame) {
        return None;
    }
    let mut part = inside(
        fill(quad).offset(frame.shift),
        max_radius(quad.radii),
        within,
    );
    if let Some(clip) = clip {
        part = inside_clip(clip.offset(frame.shift), part);
    }
    if let Some(square) = frame.clip {
        part = part.intersection(square);
    }
    if let Some(rounded) = frame.rounded {
        part = inside_clip(rounded, part);
    }
    whole_inside(part)
}

/// Whether every number `opaque_part` cuts with is finite.
fn finite(quad: &Quad, clip: Option<Clip>, frame: &FrameDraw) -> bool {
    let edges = |r: Rect| [r.left, r.top, r.right, r.bottom];
    let clip_numbers = |c: Clip| {
        let outer = c.outer().map_or([0.0; 4], edges);
        [edges(c.rect()), c.radii(), outer].concat()
    };
    let mut numbers = [edges(quad.rect), quad.border, quad.radii].concat();
    numbers.extend(frame.shift);
    numbers.extend(clip.into_iter().chain(frame.rounded).flat_map(clip_numbers));
    numbers.extend(frame.clip.into_iter().flat_map(edges));
    numbers.iter().all(|n| n.is_finite())
}

/// The quad's fill clear of its border, inset by one pixel more: the
/// shader measures its edges from the interpolated `pixel`, which can be
/// a little off at the edge (as `exact_clip_rect` in clip.wgsl allows
/// for its clips).
fn fill(quad: &Quad) -> Rect {
    let [top, right, bottom, left] = quad.border.map(|w| w.max(0.0) + EDGE_MARGIN);
    let r = quad.rect;
    Rect::new(
        r.left + left,
        r.top + top,
        r.right - right,
        r.bottom - bottom,
    )
}

/// Device pixels kept clear inside the quad's own edges.
const EDGE_MARGIN: f32 = 1.0;

/// `within` cut to `clip`: its rectangle clear of its corners, and its
/// outer rectangle.
fn inside_clip(clip: Clip, within: Rect) -> Rect {
    let cut = inside(clip.rect(), max_radius(clip.radii()), within);
    clip.outer().map_or(cut, |outer| cut.intersection(outer))
}

/// `within` cut to `rect` clear of corners of radius up to `radius`:
/// `rect` inset by it top and bottom, or left and right, whichever
/// leaves more of `within`.
fn inside(rect: Rect, radius: f32, within: Rect) -> Rect {
    if radius <= 0.0 {
        return within.intersection(rect);
    }
    let tall = Rect::new(
        rect.left + radius,
        rect.top,
        rect.right - radius,
        rect.bottom,
    );
    let wide = Rect::new(
        rect.left,
        rect.top + radius,
        rect.right,
        rect.bottom - radius,
    );
    let (tall, wide) = (within.intersection(tall), within.intersection(wide));
    if extent(tall) >= extent(wide) {
        tall
    } else {
        wide
    }
}

fn max_radius(radii: [f32; 4]) -> f32 {
    radii.into_iter().fold(0.0, f32::max)
}

fn extent(rect: Rect) -> f32 {
    if rect.is_empty() {
        0.0
    } else {
        rect.width() * rect.height()
    }
}

/// The whole pixels inside `rect`, or `None`. A NaN edge gives none.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to 0 and below 2^24
fn whole_inside(rect: Rect) -> Option<Scissor> {
    let edges = [
        rect.left.ceil(),
        rect.top.ceil(),
        rect.right.floor(),
        rect.bottom.floor(),
    ];
    if edges.iter().any(|e| !e.is_finite()) {
        return None;
    }
    let [left, top, right, bottom] = edges.map(|e| e.clamp(0.0, 16_777_216.0) as u32);
    (left < right && top < bottom).then(|| Scissor {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

#[cfg(test)]
#[path = "painter_cover_area_tests.rs"]
mod tests;
