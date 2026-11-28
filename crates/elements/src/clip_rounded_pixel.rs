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
pub(crate) fn meets_pixel(outer: BoxRect, radii: [f32; 4], [x, y]: [f32; 2]) -> bool {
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
