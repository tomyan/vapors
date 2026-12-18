//! GPU tier: the quad, shadow and clip shaders' fast paths (`quads.wgsl`,
//! `shadows.wgsl`, `clip.wgsl`) draw what the straight-line shaders draw
//! (`straight/quads.wgsl`, `straight/shadows.wgsl`, `straight/clip.wgsl`,
//! the same shaders with every fragment taking every step), byte for
//! byte, alpha included: on an opaque target and a translucent one, drawn
//! plainly and kept under a chain of rounded clips in rows. A fast path
//! that returns another value, or returns for a fragment it should not,
//! changes a byte here. The items drawn are in `fast_paths_items.rs`.

use vapors_gpu_harness::{Gpu, gpu, read_rgba8};
use vapors_scene::{Quad, Size};

use crate::fast_paths_items::{colour, quads, shadows};
use crate::{
    ClipEntry, ClipTable, FrameEncoder, QuadPipeline, ShadowPipeline, Target, TransformTable,
    clear, translation,
};

pub(crate) const SIDE: u32 = 64;
pub(crate) const OPAQUE: [u8; 4] = [40, 40, 40, 255];
pub(crate) const TRANSLUCENT: [u8; 4] = [30, 60, 90, 128];

/// Which shaders a pipeline is built from.
#[derive(Clone, Copy, Debug)]
enum Source {
    Shipped,
    Straight,
}

/// How the items are drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Drawn {
    /// In one plain draw: frame 0, no clip.
    Plainly,
    /// Kept, in a shifted frame, each in a row, under a row-relative
    /// rounded clip inside a rounded clip.
    UnderClips,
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

fn shadow_pipeline(gpu: &Gpu, source: Source) -> ShadowPipeline {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    match source {
        Source::Shipped => ShadowPipeline::new(&gpu.device, format),
        Source::Straight => ShadowPipeline::with_source(
            &gpu.device,
            format,
            &over_straight_clips(include_str!("straight/shadows.wgsl")),
        ),
    }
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
pub(crate) fn image(gpu: &Gpu, back: [u8; 4], draw: impl FnOnce(&Target<'_>)) -> Vec<u8> {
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
    quads_drawn(gpu, &mut quad_pipeline(gpu, source), &quads(), drawn, back)
}

/// The target's bytes after `pipeline` draws `items` as `drawn` on `back`.
pub(crate) fn quads_drawn(
    gpu: &Gpu,
    pipeline: &mut QuadPipeline,
    items: &[Quad],
    drawn: Drawn,
    back: [u8; 4],
) -> Vec<u8> {
    image(gpu, back, |target| match drawn {
        Drawn::Plainly => pipeline.draw(target, items),
        Drawn::UnderClips => {
            let mut tables = tables(target);
            let named = (tables.frame, &[(0, tables.clip)][..]);
            let bytes = QuadPipeline::bytes_in(items, named, &rows(items.len()));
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
pub(crate) fn first_difference(shipped: &[u8], straight: &[u8]) -> Option<String> {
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
                "{what} {drawn:?} over {back:?}: the shipped shader draws other bytes than the straight-line one (a fast path in quads.wgsl, shadows.wgsl or clip.wgsl is wrong): {}",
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
fn gpu_shadows_drawn_through_the_fast_paths_equal_the_straight_line_shader_s_byte_for_byte() {
    hold_equal("shadows", shadows_image);
}
