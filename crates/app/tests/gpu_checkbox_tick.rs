//! GPU tier: a checked checkbox's tick (action 55) is drawn at any size
//! the box takes: a box past the glyph atlas's largest page (4096 px,
//! `DEFAULT_GROWTH_LIMIT`), drawn as a shape, and one a flex line
//! stretches as tall, whose tick is an icon over its centred square
//! (`checkbox_paint.rs`, Q32). As an atlas mask the size of the box
//! (df948235), both failed the frame. Each is moved by `position:
//! relative` so a 64 px window holds the part probed.

use vapors_app::ScenePainter;
use vapors_dom::Dom;
use vapors_elements::{Document, Viewport};
use vapors_gpu_harness::{gpu, read_rgba8};
use vapors_renderer::{FrameEncoder, Target, clear};
use vapors_scene::{Color, Size};
use vapors_text::FontSystem;

/// A checked checkbox in a flex row `row_height` tall, sized by `size`
/// and moved by `left` and `top` (CSS px): a black box with a white
/// tick, on a white page.
fn page(row_height: u32, size: &str, [left, top]: [f32; 2]) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let input = doc.create_element("input");
    doc.set_attribute(input, "type", "checkbox");
    doc.set_attribute(input, "checked", "");
    doc.append(body, input);
    let css = format!(
        "body {{ margin: 0; display: flex; height: {row_height}px; background-color: #ffffff; }} \
         input {{ margin: 0; {size} background-color: #000000; border-color: #000000; \
         border-radius: 0; --vapors-mark-color: #ffffff; \
         flex-shrink: 0; position: relative; left: {left}px; top: {top}px; }}"
    );
    doc.add_stylesheet("app.css", &css).expect("parses");
    doc
}

/// `doc` drawn by a `ScenePainter` on a `width` x `height` device pixel
/// target at `scale`; the draw must succeed.
fn drawn(doc: &mut Document, [width, height]: [u32; 2], scale: f32) -> Vec<u8> {
    #[allow(clippy::cast_precision_loss)] // small sizes
    let viewport = Viewport {
        width: width as f32 / scale,
        height: height as f32 / scale,
        scale,
    };
    let update = doc.update(viewport).expect("updates");
    let gpu = gpu();
    let white = Color::from_rgba8(255, 255, 255, 255);
    let texture = clear(&gpu.device, &gpu.queue, width, height, white);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let encoder = FrameEncoder::new(&gpu.device);
    let target = Target {
        device: &gpu.device,
        queue: &gpu.queue,
        encoder: &encoder,
        view: &view,
        multisampled: None,
        viewport: Size { width, height },
        scissor: None,
    };
    let mut painter = ScenePainter::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm)
        .expect("Rgba8Unorm is drawn");
    painter.draw(&target, update).expect("the tick is drawn");
    encoder.submit(&gpu.queue).expect("no draw refused");
    read_rgba8(&gpu.device, &gpu.queue, &texture)
}

/// The red, green and blue at `(x, y)` added: 765 white, 0 black. The
/// tick's edges are antialiased, so a probe on it is "light" (over 600)
/// and one on the box "dark" (under 150), not one exact colour.
fn lightness(rgba: &[u8], width: u32, (x, y): (u32, u32)) -> u32 {
    let at = ((y * width + x) * 4) as usize;
    rgba[at..at + 3].iter().map(|&c| u32::from(c)).sum()
}

const WINDOW: u32 = 64;

/// The 64 px window's lightness at its centre and 8 px from it on each
/// side.
fn around_centre(rgba: &[u8]) -> Vec<u32> {
    let c = WINDOW / 2;
    [(c, c), (c - 8, c), (c + 8, c), (c, c - 8), (c, c + 8)]
        .into_iter()
        .map(|point| lightness(rgba, WINDOW, point))
        .collect()
}

/// A 2100 CSS px box at 2x, 4200 device px, moved so that the point
/// `(x, y)` of it (fractions) is the window's centre.
fn past_the_page(x: f32, y: f32) -> Vec<u8> {
    let half = 32.0; // WINDOW / 2
    let at = |fraction: f32| (half - fraction * 4200.0) / 2.0;
    let mut doc = page(2100, "width: 2100px; height: 2100px;", [at(x), at(y)]);
    drawn(&mut doc, [WINDOW, WINDOW], 2.0)
}

#[test]
fn gpu_a_checkbox_past_the_largest_atlas_page_draws_its_tick() {
    // When: the window on the tick's long arm, then on the box clear of it
    let arm = past_the_page(0.6, 0.45);
    let clear = past_the_page(0.25, 0.25);

    // Then: the arm is 672 px wide, so the window is all tick
    assert!(
        around_centre(&arm).iter().all(|&l| l > 600),
        "{:?}",
        around_centre(&arm)
    );
    assert!(
        around_centre(&clear).iter().all(|&l| l < 150),
        "{:?}",
        around_centre(&clear)
    );
}

#[test]
fn gpu_a_stretched_checkbox_draws_its_tick_in_its_centred_square() {
    // Given: an unsized 13 px box stretched to 4200 px by its flex row,
    // moved up so its centred square (y 2093.5..2106.5) is at 25.5..38.5
    let mut doc = page(4200, "", [0.0, -2068.0]);

    // When
    let rgba = drawn(&mut doc, [16, WINDOW], 1.0);

    // Then: the tick on its two arms; the box above and below the square
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // inside the window
    let at = |x: f32, y: f32| ((x * 13.0) as u32, (25.5 + y * 13.0) as u32);
    for point in [at(0.3, 0.6), at(0.6, 0.45)] {
        assert!(lightness(&rgba, 16, point) > 600, "tick at {point:?}");
    }
    for point in [(6, 4), (6, 60), at(0.25, 0.25), at(0.75, 0.75)] {
        assert!(lightness(&rgba, 16, point) < 150, "box at {point:?}");
    }
}
