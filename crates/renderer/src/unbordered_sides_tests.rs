//! GPU tier: a box bordered on some sides draws no border colour on the
//! others (`quads.wgsl` `inner_edge_distance`). The border's inner edge
//! once ran along each unbordered side too, so wherever that side fell
//! off pixel centres a faint line of border colour was drawn within half
//! a pixel of it. Each case below sits on fractional edges. Away from
//! its bordered sides it draws what the same box without a border draws,
//! and against the shader before the fix it changes only pixels within
//! half a pixel of an unbordered side or in a corner between two.

use vapors_gpu_harness::{Gpu, gpu};
use vapors_scene::{Color, Quad, Rect};

use crate::QuadPipeline;
use crate::fast_paths_items::colour;
use crate::fast_paths_tests::{SIDE, image};
use crate::instanced::instanced_source;

const BACK: [u8; 4] = [40, 40, 40, 255];
/// Beyond a bordered side's width, the pixels its edge ramp may reach.
const RAMP: f32 = 1.0;

/// A box with `border` (top, right, bottom, left) in one colour.
fn bordered(rect: [f32; 4], background: [u8; 4], border: [f32; 4], radii: [f32; 4]) -> Quad {
    let rule = colour([200, 30, 30, 255]);
    Quad {
        border,
        border_colors: [
            rule,
            colour([30, 200, 30, 230]),
            rule,
            colour([30, 30, 200, 160]),
        ],
        radii,
        ..Quad::fill(
            Rect::new(rect[0], rect[1], rect[2], rect[3]),
            colour(background),
        )
    }
}

/// Boxes bordered on one, two or three sides, on fractional edges.
fn cases() -> Vec<Quad> {
    vec![
        // a row's rule: transparent, a 1 px bottom border
        bordered(
            [2.25, 10.75, 61.5, 30.4],
            [0, 0, 0, 0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0; 4],
        ),
        // opaque, bordered on top and left
        bordered(
            [3.6, 4.3, 50.2, 40.7],
            [250, 250, 250, 255],
            [2.0, 0.0, 0.0, 1.0],
            [0.0; 4],
        ),
        // transparent, half a pixel on the right in a translucent colour
        bordered(
            [5.5, 6.25, 40.75, 58.5],
            [0, 0, 0, 0],
            [0.0, 0.5, 0.0, 0.0],
            [0.0; 4],
        ),
        // translucent, bordered on the left, its two corners between unbordered sides rounded
        // (a rounded corner where a border meets none is refused upstream: `decoration.rs`)
        bordered(
            [4.25, 8.5, 58.75, 52.25],
            [10, 20, 200, 128],
            [0.0, 0.0, 0.0, 3.0],
            [0.0, 6.0, 6.0, 0.0],
        ),
        // transparent, top and left bordered alike with a rounded corner between them, and a
        // rounded corner between the two unbordered sides
        bordered(
            [3.5, 5.25, 60.75, 57.5],
            [0, 0, 0, 0],
            [2.0, 0.0, 0.0, 2.0],
            [5.0, 0.0, 4.0, 0.0],
        ),
        // opaque, bordered on all but the top
        bordered(
            [1.5, 2.5, 62.5, 61.5],
            [250, 250, 250, 255],
            [0.0, 1.0, 1.0, 1.0],
            [0.0; 4],
        ),
    ]
}

fn draw(gpu: &Gpu, source: &str, quad: Quad) -> Vec<u8> {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut pipeline = QuadPipeline::with_source(&gpu.device, format, &instanced_source(source));
    image(gpu, BACK, |target| pipeline.draw(target, &[quad]))
}

/// The shipped shader as it was before the fix: the border's inner edge
/// on every side.
fn before_the_fix() -> String {
    let shipped = include_str!("quads.wgsl");
    let call = "inner_edge_distance(in.pixel, inner_rect, inner_radii, in.border)";
    assert_eq!(
        shipped.matches(call).count(),
        1,
        "quads.wgsl no longer calls `{call}` once; update this test's reference"
    );
    shipped.replace(call, "rounded_distance(in.pixel, inner_rect, inner_radii)")
}

/// The centre of pixel `index` of the SIDE square.
fn centre(index: usize) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)] // pixel coordinates are small
    let (x, y) = (
        (index % SIDE as usize) as f32,
        (index / SIDE as usize) as f32,
    );
    (x + 0.5, y + 0.5)
}

/// Each side's distance inward from the box's edge to `(x, y)`: top, right, bottom, left.
fn inward(quad: &Quad, (x, y): (f32, f32)) -> [f32; 4] {
    let r = quad.rect;
    [y - r.top, r.right - x, r.bottom - y, x - r.left]
}

/// Whether `(x, y)` is in a corner's square, grown by `margin`, for each
/// corner whose two sides (top-left: top and left, ...) pass `sides`.
fn in_corner(
    quad: &Quad,
    at: (f32, f32),
    margin: f32,
    sides: impl Fn(usize, usize) -> bool,
) -> bool {
    let d = inward(quad, at);
    let pairs = [(0, 3), (0, 1), (2, 1), (2, 3)];
    pairs
        .iter()
        .zip(quad.radii)
        .any(|(&(a, b), r)| r > 0.0 && sides(a, b) && d[a] < r + margin && d[b] < r + margin)
}

/// Near a bordered side: in its width and ramp, or in a corner it meets.
fn near_border(quad: &Quad, at: (f32, f32)) -> bool {
    let d = inward(quad, at);
    let bordered = |side: usize| quad.border[side] > 0.0;
    (0..4).any(|side| bordered(side) && d[side] < quad.border[side] + RAMP)
        || in_corner(quad, at, RAMP, |a, b| bordered(a) || bordered(b))
}

/// Within half a pixel of an unbordered side, or in a corner between two.
fn near_unbordered(quad: &Quad, at: (f32, f32)) -> bool {
    let d = inward(quad, at);
    let unbordered = |side: usize| quad.border[side] <= 0.0;
    (0..4).any(|side| unbordered(side) && d[side].abs() <= 0.5)
        || in_corner(quad, at, 0.5, |a, b| unbordered(a) && unbordered(b))
}

/// The first pixel where `a` and `b` differ and `counted` holds, and how many such pixels.
fn differing(a: &[u8], b: &[u8], counted: impl Fn((f32, f32)) -> bool) -> (Option<String>, usize) {
    let (a, _) = a.as_chunks::<4>();
    let (b, _) = b.as_chunks::<4>();
    let mut found = (0..a.len()).filter(|&i| a[i] != b[i] && counted(centre(i)));
    let first = found
        .next()
        .map(|i| format!("pixel {:?}: {:?} against {:?}", centre(i), a[i], b[i]));
    (first.clone(), usize::from(first.is_some()) + found.count())
}

#[test]
fn gpu_an_unbordered_side_draws_what_the_box_without_a_border_draws() {
    let gpu = gpu();
    for quad in cases() {
        // Given
        let plain = Quad {
            border: [0.0; 4],
            border_colors: [Color::from_rgba8(0, 0, 0, 0); 4],
            ..quad
        };

        // When
        let with = draw(&gpu, include_str!("quads.wgsl"), quad);
        let without = draw(&gpu, include_str!("quads.wgsl"), plain);

        // Then
        let (first, count) = differing(&with, &without, |at| !near_border(&quad, at));
        assert!(
            first.is_none(),
            "{quad:?}: away from its bordered sides it draws other pixels than without a border, at {count} pixels (border colour on an unbordered side); first {}",
            first.unwrap_or_default()
        );
    }
}

#[test]
fn gpu_the_fix_changes_only_pixels_along_unbordered_sides() {
    let gpu = gpu();
    let before = before_the_fix();
    let mut changed = 0;
    for quad in cases() {
        // When
        let now = draw(&gpu, include_str!("quads.wgsl"), quad);
        let was = draw(&gpu, &before, quad);

        // Then
        let (first, count) = differing(&now, &was, |at| !near_unbordered(&quad, at));
        assert!(
            first.is_none(),
            "{quad:?}: the fix changed {count} pixels away from its unbordered sides (a bordered side must draw as before); first {}",
            first.unwrap_or_default()
        );
        changed += differing(&now, &was, |_| true).1;
    }
    assert!(
        changed > 100,
        "the cases changed only {changed} pixels against the shader before the fix: they no longer reach the line it removed"
    );
}
