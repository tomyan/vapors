//! GPU tier: the quad and clip shaders' fast paths (`quads.wgsl`,
//! `clip.wgsl`) draw what the straight-line shaders draw
//! (`straight/quads.wgsl`, `straight/clip.wgsl`, the same shaders with
//! every fragment taking every step), byte for byte, alpha included: on
//! an opaque target and a translucent one, drawn plainly and kept under
//! a chain of rounded clips in rows. A fast path that returns another
//! value, or returns for a fragment it should not, changes a byte here.

use vapors_gpu_harness::{Gpu, gpu, read_rgba8};
use vapors_scene::{Color, Quad, Rect, Shadow, Size};

use crate::{
    ClipEntry, ClipTable, FrameEncoder, QuadPipeline, ShadowPipeline, Target, TransformTable,
    clear, translation,
};

const SIDE: u32 = 64;
const OPAQUE: [u8; 4] = [40, 40, 40, 255];
const TRANSLUCENT: [u8; 4] = [30, 60, 90, 128];

/// Which shaders a pipeline is built from.
#[derive(Clone, Copy, Debug)]
enum Source {
    Shipped,
    Straight,
}

/// How the items are drawn.
#[derive(Clone, Copy, Debug)]
enum Drawn {
    /// In one plain draw: frame 0, no clip.
    Plainly,
    /// Kept, in a shifted frame, each in a row, under a row-relative
    /// rounded clip inside a rounded clip.
    UnderClips,
}

fn colour([red, green, blue, alpha]: [u8; 4]) -> Color {
    Color::from_rgba8(red, green, blue, alpha)
}

/// An instanced pipeline's source over the straight-line clip shader,
/// as `instanced_source` builds it over the shipped one.
fn over_straight_clips(own: &str) -> String {
    format!(
        "{}{}{}@group(0) @binding(2) var<storage, read> clips: array<Clip>;\n{own}",
        include_str!("transform_table.wgsl"),
        crate::clip_table::clip_prelude(),
        include_str!("straight/clip.wgsl"),
    )
}

fn quad_pipeline(gpu: &Gpu, source: Source) -> QuadPipeline {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    match source {
        Source::Shipped => QuadPipeline::new(&gpu.device, format),
        Source::Straight => QuadPipeline::with_source(
            &gpu.device,
            format,
            &over_straight_clips(include_str!("straight/quads.wgsl")),
        ),
    }
}

/// The shadow shader has no straight-line copy of its own: its fast path
/// has its own test (`tests/gpu_shadow_under_caster.rs`). Here it is
/// built over the straight-line clip shader, whose distance it calls.
fn shadow_pipeline(gpu: &Gpu, source: Source) -> ShadowPipeline {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    match source {
        Source::Shipped => ShadowPipeline::new(&gpu.device, format),
        Source::Straight => ShadowPipeline::with_source(
            &gpu.device,
            format,
            &over_straight_clips(include_str!("shadows.wgsl")),
        ),
    }
}

/// Boxes of each kind the fast paths tell apart, on fractional edges.
fn quads() -> Vec<Quad> {
    let none = Color::from_rgba8(0, 0, 0, 0);
    let fill = |rect: [f32; 4], rgba: [u8; 4]| {
        Quad::fill(Rect::new(rect[0], rect[1], rect[2], rect[3]), colour(rgba))
    };
    vec![
        // opaque, no border, square corners
        fill([2.25, 2.5, 30.0, 14.0], [200, 30, 30, 255]),
        // opaque, no border, each corner its own radius, one of them none
        Quad {
            radii: [6.0, 0.0, 3.5, 10.0],
            ..fill([33.5, 3.0, 61.0, 20.0], [30, 200, 30, 255])
        },
        // a row: transparent, a 1 px rule under it
        Quad {
            border: [0.0, 0.0, 1.0, 0.0],
            border_colors: [none, none, colour([243, 244, 246, 255]), none],
            ..fill([0.0, 22.0, 64.0, 31.0], [0, 0, 0, 0])
        },
        // transparent, four borders of their own widths and colours, rounded
        Quad {
            border: [1.0, 2.0, 3.0, 4.0],
            border_colors: [
                colour([255, 0, 0, 255]),
                colour([0, 255, 0, 255]),
                colour([0, 0, 255, 255]),
                colour([255, 255, 255, 200]),
            ],
            radii: [5.0; 4],
            ..fill([4.5, 33.0, 28.25, 60.0], [0, 0, 0, 0])
        },
        // translucent fill under a translucent border
        Quad {
            border: [2.0; 4],
            border_colors: [colour([250, 120, 0, 128]); 4],
            radii: [8.0, 2.0, 8.0, 2.0],
            ..fill([31.0, 34.5, 62.0, 61.0], [10, 20, 200, 128])
        },
        // nothing to see: a transparent fill and transparent borders
        Quad {
            border: [3.0; 4],
            border_colors: [none; 4],
            ..fill([20.0, 8.0, 44.0, 50.0], [0, 0, 0, 0])
        },
        // opaque with one translucent border, over the others
        Quad {
            border: [0.0, 0.0, 0.0, 4.0],
            border_colors: [none, none, none, colour([0, 0, 0, 64])],
            radii: [0.0, 3.0, 0.0, 0.0],
            ..fill([10.0, 26.0, 54.0, 40.0], [250, 250, 250, 255])
        },
    ]
}

/// A blurred and a sharp shadow, rounded, each under its caster's edge.
fn shadows() -> Vec<Shadow> {
    let shadow = |at: [f32; 2], blur: f32, radii: [f32; 4]| {
        let caster = Rect::new(at[0], at[1], at[0] + 24.5, at[1] + 20.0);
        Shadow {
            rect: caster.offset([1.5, 2.0]),
            radii,
            blur,
            color: colour([0, 0, 0, 200]),
            caster,
            caster_radii: radii,
        }
    };
    vec![
        shadow([4.25, 5.0], 6.0, [6.0, 0.0, 6.0, 3.0]),
        shadow([34.0, 36.5], 0.0, [0.0, 8.0, 2.0, 0.0]),
    ]
}

/// The tables of a kept draw: a frame shifted by 1.5, 0.25, two rows,
/// and a row-relative rounded clip inside a rounded clip; the frame's
/// entry, the rows' first entry and the inner clip's.
struct Tables {
    transforms: TransformTable,
    clips: ClipTable,
    frame: u32,
    rows_base: u32,
    clip: u32,
}

fn tables(target: &Target<'_>) -> Tables {
    let mut transforms = TransformTable::new(target.device, "fast paths transforms");
    let frame = transforms.take(target.encoder, 1).expect("room");
    transforms.set(
        target.encoder,
        target.queue,
        frame,
        &[translation([1.5, 0.25])],
    );
    let rows_base = transforms.take(target.encoder, 2).expect("room");
    let rows = [translation([0.0, 0.0]), translation([0.75, 2.0])];
    transforms.set(target.encoder, target.queue, rows_base, &rows);
    let mut clips = ClipTable::new(target.device, "fast paths clips");
    let outer = clips.take(target.encoder, 1).expect("room");
    let rounded = ClipEntry::rounded([5.5, 4.25, 58.0, 59.5], [12.0, 0.0, 7.5, 3.0], frame);
    clips.set(target.encoder, target.queue, outer, rounded);
    let clip = clips.take(target.encoder, 1).expect("room");
    let inner = ClipEntry {
        parent: outer,
        row_relative: true,
        ..ClipEntry::rounded([1.0, 1.0, 60.0, 57.25], [4.0; 4], frame)
    };
    clips.set(target.encoder, target.queue, clip, inner);
    Tables {
        transforms,
        clips,
        frame,
        rows_base,
        clip,
    }
}

/// Item `i` of `count` in row `i % 2`.
fn rows(count: usize) -> Vec<u32> {
    (0..count).map(|i| u32::from(i % 2 == 1)).collect()
}

/// The target's bytes after `draw` on a SIDE square cleared to `back`.
fn image(gpu: &Gpu, back: [u8; 4], draw: impl FnOnce(&Target<'_>)) -> Vec<u8> {
    let texture = clear(&gpu.device, &gpu.queue, SIDE, SIDE, colour(back));
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let encoder = FrameEncoder::new(&gpu.device);
    draw(&Target {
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
    });
    encoder.submit(&gpu.queue).expect("no draw refused");
    read_rgba8(&gpu.device, &gpu.queue, &texture)
}

fn quads_image(gpu: &Gpu, source: Source, drawn: Drawn, back: [u8; 4]) -> Vec<u8> {
    let mut pipeline = quad_pipeline(gpu, source);
    let items = quads();
    image(gpu, back, |target| match drawn {
        Drawn::Plainly => pipeline.draw(target, &items),
        Drawn::UnderClips => {
            let mut tables = tables(target);
            let named = (tables.frame, &[(0, tables.clip)][..]);
            let bytes = QuadPipeline::bytes_in(&items, named, &rows(items.len()));
            let range = pipeline.keep(target, &bytes).expect("room");
            let table = (&mut tables.transforms, &mut tables.clips, tables.rows_base);
            pipeline.draw_kept(target, &range, table);
            pipeline.release(range);
        }
    })
}

fn shadows_image(gpu: &Gpu, source: Source, drawn: Drawn, back: [u8; 4]) -> Vec<u8> {
    let mut pipeline = shadow_pipeline(gpu, source);
    let items = shadows();
    image(gpu, back, |target| match drawn {
        Drawn::Plainly => pipeline.draw(target, &items),
        Drawn::UnderClips => {
            let mut tables = tables(target);
            let named = (tables.frame, &[(0, tables.clip)][..]);
            let bytes = ShadowPipeline::bytes_in(&items, named, &rows(items.len()));
            let range = pipeline.keep(target, &bytes).expect("room");
            let table = (&mut tables.transforms, &mut tables.clips, tables.rows_base);
            pipeline.draw_kept(target, &range, table);
            pipeline.release(range);
        }
    })
}

/// The first pixel where the two images differ, with both values.
fn first_difference(shipped: &[u8], straight: &[u8]) -> Option<String> {
    let (shipped, _) = shipped.as_chunks::<4>();
    let (straight, _) = straight.as_chunks::<4>();
    let at = shipped.iter().zip(straight).position(|(a, b)| a != b)?;
    let (x, y) = (at % SIDE as usize, at / SIDE as usize);
    let differing = shipped.iter().zip(straight).filter(|(a, b)| a != b).count();
    Some(format!(
        "pixel ({x}, {y}): shipped {:?}, straight {:?}; {differing} pixels differ",
        shipped[at], straight[at]
    ))
}

/// Holds `image` equal under both sources, for each way of drawing on
/// each background, and holds that each picture drew something.
fn hold_equal(what: &str, image: impl Fn(&Gpu, Source, Drawn, [u8; 4]) -> Vec<u8>) {
    let gpu = gpu();
    for back in [OPAQUE, TRANSLUCENT] {
        for drawn in [Drawn::Plainly, Drawn::UnderClips] {
            // When
            let shipped = image(&gpu, Source::Shipped, drawn, back);
            let straight = image(&gpu, Source::Straight, drawn, back);

            // Then
            let (pixels, _) = straight.as_chunks::<4>();
            let painted = pixels.iter().filter(|pixel| **pixel != back).count();
            assert!(
                painted > 200,
                "{what} {drawn:?} over {back:?}: the straight-line picture paints {painted} pixels, too few to hold anything"
            );
            let difference = first_difference(&shipped, &straight);
            assert!(
                difference.is_none(),
                "{what} {drawn:?} over {back:?}: the shipped shader draws other bytes than the straight-line one (a fast path in quads.wgsl or clip.wgsl is wrong): {}",
                difference.unwrap_or_default()
            );
        }
    }
}

#[test]
fn gpu_quads_drawn_through_the_fast_paths_equal_the_straight_line_shader_s_byte_for_byte() {
    hold_equal("quads", quads_image);
}

#[test]
fn gpu_shadows_over_the_fast_clip_distance_equal_those_over_the_straight_line_one() {
    hold_equal("shadows", shadows_image);
}
