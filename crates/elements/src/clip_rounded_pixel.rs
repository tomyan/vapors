//! A point's hit square against a rounded rect, as Chromium hit-tests:
//! the 1x1 px square [x, x+1) x [y, y+1) from the point, not the point,
//! so a hit leans toward the box at every curve but a bottom-right one
//! (the corpus's `rounded_box.events` holds Chromium's answers, fractional
//! points included). The one answer for every rounded hit: a box's own
//! border box, the rounded clip it is under, and a frame's rounded clip.

use vapors_scene::Rect;

use crate::layout::BoxRect;

/// Whether the square [x, x+1) x [y, y+1) meets `outer` rounded by
/// `radii` (CSS px, top-left, top-right, bottom-right, bottom-left): the
/// square cut to the rect is not empty, and at each corner whose r x r
/// square holds it whole, its point nearest the curve's centre is within
/// the radius. What reaches outside every corner's square meets the
/// rect's straight part.
///
/// Exact only for radii fitted to the rect (Backgrounds 3 §5.5: adjacent
/// radii sum to at most their side), so no two corners' squares overlap
/// and a cut leaving one crosses its edge line, which is inside the shape.
/// The radii are fitted again to `outer` here, as their callers fit them
/// to the same box elsewhere (`border_radii`, `padding_radii`, a frame's
/// rounded clip) and f32 rounding of a moved rect's edges can put their
/// sum past this side by a fraction of a pixel. Panics on a non-finite
/// point, rect or radius, and on radii the fit moves by more than
/// `FIT_DRIFT`, naming them.
pub(crate) fn meets_pixel(outer: BoxRect, radii: [f32; 4], point: [f32; 2]) -> bool {
    let radii = fitted_here(outer, radii, point);
    let [x, y] = point;
    let rect = super::rect(outer);
    let cut = Rect::new(
        x.max(rect.left),
        y.max(rect.top),
        (x + 1.0).min(rect.right),
        (y + 1.0).min(rect.bottom),
    );
    if cut.left >= cut.right || cut.top >= cut.bottom {
        return false;
    }
    (0..4).all(|corner| meets_corner(rect, radii[corner], corner, cut))
}

/// The most a radius may move when fitted again to the rect a hit is
/// tested against: f32 rounding of the same box's edges at another place
/// is under half an ulp of its coordinates, which is 0.5px only past
/// 2^23 px (8,388,608), beyond the depth a lane frames for. More is radii
/// fitted to another box, refused.
const FIT_DRIFT: f32 = 0.5;

/// `radii` fitted to `outer` (`corners::fitted`). Panics, naming them,
/// when `point`, `outer` or `radii` are not finite, or when the fit moves
/// a radius by more than `FIT_DRIFT` or one is below 0.
fn fitted_here(outer: BoxRect, radii: [f32; 4], point: [f32; 2]) -> [f32; 4] {
    let rect = [outer.x, outer.y, outer.width, outer.height];
    let finite = point
        .iter()
        .chain(&radii)
        .chain(&rect)
        .all(|v| v.is_finite());
    assert!(
        finite,
        "a hit square at {point:?} against {outer:?} with radii {radii:?}: the point, rect and \
         radii must be finite; reproduce with `cargo xtask test`"
    );
    let fitted = crate::corners::fitted(radii, super::rect(outer));
    let moved = radii
        .iter()
        .zip(fitted)
        .map(|(r, f)| r - f)
        .fold(0.0, f32::max);
    assert!(
        radii.iter().all(|r| *r >= 0.0) && moved <= FIT_DRIFT,
        "a hit square at {point:?} against {outer:?} with radii {radii:?}: the radii are not \
         fitted to the rect (fitting moves one {moved}px, past {FIT_DRIFT}; corners::fitted); \
         reproduce with `cargo xtask test`"
    );
    fitted
}

/// Whether `cut`, within `rect`, keeps a point inside corner `corner`'s
/// curve of `radius`: true when it reaches out of that corner's square;
/// else its point nearest the curve's centre within the radius.
fn meets_corner(rect: Rect, radius: f32, corner: usize, cut: Rect) -> bool {
    if radius <= 0.0 {
        return true;
    }
    let (cx, cy) = super::centre(rect, radius, corner);
    let within_x = if corner == 0 || corner == 3 {
        cut.right <= cx
    } else {
        cut.left >= cx
    };
    let within_y = if corner < 2 {
        cut.bottom <= cy
    } else {
        cut.top >= cy
    };
    if !(within_x && within_y) {
        return true;
    }
    let nearest = (cx.clamp(cut.left, cut.right), cy.clamp(cut.top, cut.bottom));
    (nearest.0 - cx).hypot(nearest.1 - cy) <= radius
}

#[cfg(test)]
#[path = "clip_rounded_pixel_tests.rs"]
mod tests;
