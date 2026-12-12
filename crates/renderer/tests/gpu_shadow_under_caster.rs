//! GPU tier: a shadow leaves the pixels under its caster as they were,
//! draws in full outside it, and on the caster's one-pixel edge draws
//! the share of the pixel outside the caster. The shader returns early
//! under the caster (`shadows.wgsl`), so this holds the three cases
//! apart: a wrong early-out changes an edge pixel.
//!
//! The oracle is the same shadow drawn with its caster off the target,
//! which takes the full path on every pixel.

use vapors_gpu_harness::{gpu, read_rgba8};
use vapors_renderer::{FrameEncoder, ShadowPipeline, Target, clear};
use vapors_scene::{Color, Rect, Shadow, Size};

const SIDE: u32 = 48;
const BACK: u8 = 200;
/// The caster: its left and top edges a quarter into a pixel, so those
/// pixels are a quarter outside it.
const CASTER: [f32; 4] = [6.25, 6.25, 34.0, 34.0];
const RADIUS: f32 = 6.0;

/// The shadow of CASTER, moved 2 px left and up so that it lies over the
/// caster's fractional edges, with `blur`; cast by `caster`.
fn shadow(blur: f32, caster: Rect) -> Shadow {
    let [left, top, right, bottom] = CASTER;
    Shadow {
        rect: Rect::new(left - 2.0, top - 2.0, right - 2.0, bottom - 2.0),
        radii: [RADIUS; 4],
        blur,
        color: Color::from_rgba8(0, 0, 0, 255),
        caster,
        caster_radii: [RADIUS; 4],
    }
}

/// The red channel of each pixel of `shadow` drawn over BACK.
fn drawn(shadow: Shadow) -> Vec<u8> {
    let gpu = gpu();
    let back = Color::from_rgba8(BACK, BACK, BACK, 255);
    let texture = clear(&gpu.device, &gpu.queue, SIDE, SIDE, back);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let encoder = FrameEncoder::new(&gpu.device);
    let target = Target {
        device: &gpu.device,
        queue: &gpu.queue,
        encoder: &encoder,
        view: &view,
        multisampled: None,
        viewport: Size {
            width: SIDE,
            height: SIDE,
        },
        scissor: None,
    };
    ShadowPipeline::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm).draw(&target, &[shadow]);
    encoder.submit(&gpu.queue).expect("no draw refused");
    let pixels = read_rgba8(&gpu.device, &gpu.queue, &texture);
    let (rgba, _) = pixels.as_chunks::<4>();
    rgba.iter().map(|pixel| pixel[0]).collect()
}

/// `clip.wgsl`'s `corner_term`.
fn corner_term(p: [f32; 2], corner: [f32; 2], inward: [f32; 2]) -> f32 {
    let centre = [
        corner[0] + inward[0] * RADIUS,
        corner[1] + inward[1] * RADIUS,
    ];
    let in_square = (p[0] - centre[0]) * inward[0] < 0.0 && (p[1] - centre[1]) * inward[1] < 0.0;
    if in_square {
        (p[0] - centre[0]).hypot(p[1] - centre[1]) - RADIUS
    } else {
        -1e9
    }
}

/// `clip.wgsl`'s `rounded_distance` from the centre of pixel `x`, `y` to
/// CASTER.
#[allow(clippy::cast_precision_loss)] // pixel indices below 48
fn caster_distance(x: u32, y: u32) -> f32 {
    let p = [x as f32 + 0.5, y as f32 + 0.5];
    let [left, top, right, bottom] = CASTER;
    let q = [
        (left - p[0]).max(p[0] - right),
        (top - p[1]).max(p[1] - bottom),
    ];
    q[0].max(q[1])
        .max(corner_term(p, [left, top], [1.0, 1.0]))
        .max(corner_term(p, [right, top], [-1.0, 1.0]))
        .max(corner_term(p, [right, bottom], [-1.0, -1.0]))
        .max(corner_term(p, [left, bottom], [1.0, -1.0]))
}

/// How many pixels fell under the caster, outside it, and on its edge
/// with a visible shadow.
#[derive(Debug, Default)]
struct Seen {
    under: u32,
    outside: u32,
    edge_shaded: u32,
}

/// Holds each pixel of `with` (the caster in place) to `free` (the caster
/// off the target) by where the pixel is against the caster.
fn hold(with: &[u8], free: &[u8], blur: f32) -> Seen {
    let mut seen = Seen::default();
    for y in 0..SIDE {
        for x in 0..SIDE {
            let at = (y * SIDE + x) as usize;
            let outside = 0.5 + caster_distance(x, y);
            // a pixel within a thousandth of either end of the edge ramp is
            // left out: the CPU and the GPU may round it to different sides
            if (outside.abs() < 1e-3) || ((outside - 1.0).abs() < 1e-3) {
                continue;
            }
            if outside <= 0.0 {
                seen.under += 1;
                assert_eq!(
                    with[at], BACK,
                    "blur {blur}: pixel ({x}, {y}) is under the caster and must keep the background"
                );
            } else if outside >= 1.0 {
                seen.outside += 1;
                assert_eq!(
                    with[at], free[at],
                    "blur {blur}: pixel ({x}, {y}) is outside the caster and must equal the shadow drawn with no caster over it"
                );
            } else {
                let shade = f32::from(BACK) - f32::from(free[at]);
                let expected = f32::from(BACK) - outside * shade;
                assert!(
                    (f32::from(with[at]) - expected).abs() <= 1.5,
                    "blur {blur}: pixel ({x}, {y}) is {outside} outside the caster: expected about {expected}, drawn {}",
                    with[at]
                );
                if outside * shade > 10.0 {
                    seen.edge_shaded += 1;
                }
            }
        }
    }
    seen
}

#[test]
fn gpu_a_shadow_keeps_the_background_under_its_caster_and_shades_the_edge_by_its_share() {
    for blur in [0.0, 8.0] {
        // Given
        let [left, top, right, bottom] = CASTER;
        let over = Rect::new(left, top, right, bottom);
        let off_target = Rect::new(-100.0, -100.0, -90.0, -90.0);

        // When
        let with = drawn(shadow(blur, over));
        let free = drawn(shadow(blur, off_target));

        // Then
        let seen = hold(&with, &free, blur);
        assert!(
            seen.under > 500 && seen.outside > 500,
            "blur {blur}: the picture must hold pixels under and outside the caster: {seen:?}"
        );
        assert!(
            seen.edge_shaded >= 20,
            "blur {blur}: the caster's fractional edges must hold shaded pixels, or a wrong early-out passes: {seen:?}"
        );
    }
}
