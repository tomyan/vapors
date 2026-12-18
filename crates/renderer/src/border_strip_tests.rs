//! GPU tier: what the quad shader rasterises (`quads.wgsl` `drawn_rect`).
//! A box with a transparent background, square corners and one bordered
//! side covers only that side's band, one pixel wider inward; every other
//! box covers its whole rect. The pipeline here is the shipped vertex
//! stage with a fragment stage that paints every fragment it is given, so
//! the painted pixels are those rasterised. A box whose transform scales
//! is never cut, as its fragments' pixels are interpolated. That the
//! strip draws the same bytes as the whole rect is
//! `strip_geometry_tests.rs`'s to hold.

use vapors_gpu_harness::gpu;
use vapors_scene::{Quad, Rect};

use crate::fast_paths_items::colour;
use crate::fast_paths_tests::{SIDE, image};
use crate::instanced::instanced_source;
use crate::{ClipTable, QuadPipeline, Target, TransformTable, translation};

const BACK: [u8; 4] = [0, 0, 0, 255];
const PAINT: [u8; 4] = [255, 0, 0, 255];

/// quads.wgsl with a fragment stage that paints each fragment opaque red.
fn every_fragment_painted() -> String {
    let shipped = include_str!("quads.wgsl");
    let entry = "@fragment\nfn fs_main(";
    assert_eq!(
        shipped.matches(entry).count(),
        1,
        "quads.wgsl no longer declares `{entry}` once; update this test"
    );
    shipped.replace(entry, "@fragment\nfn fs_shaded(")
        + "\n@fragment\nfn fs_main(in: Out) -> @location(0) vec4<f32> { return vec4(1.0, 0.0, 0.0, 1.0); }\n"
}

/// A box over `rect` with `border` (top, right, bottom, left), `background` and `radii`.
fn quad(rect: [f32; 4], border: [f32; 4], background: [u8; 4], radii: [f32; 4]) -> Quad {
    Quad {
        border,
        border_colors: [colour([200, 200, 200, 255]); 4],
        radii,
        ..Quad::fill(
            Rect::new(rect[0], rect[1], rect[2], rect[3]),
            colour(background),
        )
    }
}

const CLEAR: [u8; 4] = [0, 0, 0, 0];
const SQUARE: [f32; 4] = [0.0; 4];

/// A case: its name, the box, and the pixels (left, top, right, bottom,
/// whole pixels, end exclusive) whose centres it covers.
type Case = (&'static str, Quad, [u32; 4]);

/// One-sided border-only boxes: each covers its band.
fn banded() -> Vec<Case> {
    let (clear, square) = (CLEAR, SQUARE);
    vec![
        (
            "bottom 1 px",
            quad([0.0, 22.0, 64.0, 31.0], [0.0, 0.0, 1.0, 0.0], clear, square),
            [0, 29, 64, 31],
        ),
        (
            "top 2 px",
            quad([4.0, 10.0, 60.0, 20.0], [2.0, 0.0, 0.0, 0.0], clear, square),
            [4, 10, 60, 13],
        ),
        (
            "right 0.5 px, fractional",
            quad(
                [10.5, 5.0, 40.25, 50.0],
                [0.0, 0.5, 0.0, 0.0],
                clear,
                square,
            ),
            [39, 5, 40, 50],
        ),
        (
            "left 3 px, fractional",
            quad([2.25, 3.0, 30.0, 40.0], [0.0, 0.0, 0.0, 3.0], clear, square),
            [2, 3, 6, 40],
        ),
        (
            "band wider than the box",
            quad([0.0, 10.0, 64.0, 11.5], [0.0, 0.0, 1.0, 0.0], clear, square),
            [0, 10, 64, 11],
        ),
    ]
}

/// Boxes outside the rule: each covers its whole rect.
fn whole() -> Vec<Case> {
    let (clear, square) = (CLEAR, SQUARE);
    vec![
        (
            "two sides: whole",
            quad([4.0, 4.0, 20.0, 20.0], [0.0, 0.0, 1.0, 1.0], clear, square),
            [4, 4, 20, 20],
        ),
        (
            "a background: whole",
            quad(
                [4.0, 4.0, 20.0, 20.0],
                [0.0, 0.0, 1.0, 0.0],
                [9, 9, 9, 1],
                square,
            ),
            [4, 4, 20, 20],
        ),
        (
            "a rounded corner: whole",
            quad(
                [4.0, 4.0, 20.0, 20.0],
                [0.0, 0.0, 1.0, 0.0],
                clear,
                [0.0, 0.0, 2.0, 0.0],
            ),
            [4, 4, 20, 20],
        ),
    ]
}

/// The first pixel painted outside `want` or left unpainted inside it.
fn first_wrong(pixels: &[u8], [left, top, right, bottom]: [u32; 4]) -> Option<(u32, u32, [u8; 4])> {
    let (pixels, _) = pixels.as_chunks::<4>();
    (0..SIDE * SIDE).find_map(|i| {
        let (x, y) = (i % SIDE, i / SIDE);
        let inside = (left..right).contains(&x) && (top..bottom).contains(&y);
        let painted = pixels[i as usize] == PAINT;
        (inside != painted).then_some((x, y, pixels[i as usize]))
    })
}

#[test]
fn gpu_a_one_sided_border_only_box_rasterises_only_its_band() {
    let gpu = gpu();
    let source = instanced_source(&every_fragment_painted());
    for (name, quad, want) in banded().into_iter().chain(whole()) {
        // Given
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut pipeline = QuadPipeline::with_source(&gpu.device, format, &source);

        // When
        let pixels = image(&gpu, BACK, |target| pipeline.draw(target, &[quad]));

        // Then
        let wrong = first_wrong(&pixels, want);
        assert!(
            wrong.is_none(),
            "{name}: the rasterised pixels are not {want:?} (quads.wgsl `drawn_rect`); first wrong pixel {wrong:?}"
        );
    }
}

/// `pipeline`'s pixels for `quad` kept in a frame placed by `frame`, in
/// row 0 of an untransformed row, with no clip.
fn kept_in_frame(pipeline: &mut QuadPipeline, target: &Target<'_>, quad: Quad, frame: [f32; 16]) {
    let mut transforms = TransformTable::new(target.device, "strip frame");
    let at = transforms.take(target.encoder, 1).expect("room");
    transforms.set(target.encoder, target.queue, at, &[frame]);
    let rows_base = transforms.take(target.encoder, 1).expect("room");
    let still = translation([0.0, 0.0]);
    transforms.set(target.encoder, target.queue, rows_base, &[still]);
    let mut clips = ClipTable::new(target.device, "strip clips");
    let bytes = QuadPipeline::bytes_in(&[quad], (at, &[(0, 0)]), &[0]);
    let range = pipeline.keep(target, &bytes).expect("room");
    pipeline.draw_kept(target, &range, (&mut transforms, &mut clips, rows_base));
    pipeline.release(range);
}

#[test]
fn gpu_a_one_sided_border_only_box_whose_frame_scales_rasterises_whole() {
    // Given: a box that would be cut, in a frame scaled by 2 about the origin
    let gpu = gpu();
    let source = instanced_source(&every_fragment_painted());
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut pipeline = QuadPipeline::with_source(&gpu.device, format, &source);
    let boxed = quad([2.0, 3.0, 30.0, 20.0], [0.0, 0.0, 1.0, 0.0], CLEAR, SQUARE);
    let mut doubled = translation([0.0, 0.0]);
    (doubled[0], doubled[5]) = (2.0, 2.0);

    // When
    let pixels = image(&gpu, BACK, |target| {
        kept_in_frame(&mut pipeline, target, boxed, doubled);
    });

    // Then
    let wrong = first_wrong(&pixels, [4, 6, 60, 40]);
    assert!(
        wrong.is_none(),
        "a scaled box's rasterised pixels are not its whole rect, doubled (quads.wgsl `vs_main` cuts only a box that only translates); first wrong pixel {wrong:?}"
    );
}
