//! The fixture drawn by `ElementsApp` after its badges are put in under
//! every row, taken out and put in again equals the same state drawn
//! whole: the document with everything it keeps forgotten
//! (`Document::forget_kept`), drawn by a new app. Each badge overlaps its
//! row's tag: before the tag, the tag paints over it, so a badge spliced
//! after the tag in place of before it shows; after the tag, it paints
//! over the tag, so a badge spliced before the tag shows.

use std::{any::Any, cell::RefCell, rc::Rc};

use vapors_app::ElementsApp;
use vapors_dom::NodeId;
use vapors_elements::Document;
use vapors_gpu_harness::{Gpu, gpu, read_rgba8};
use vapors_layer_rows_fixture::layer_rows::{LayerRows, LayerRowsProps};
use vapors_layer_rows_fixture::layer_rows_after::{LayerRowsAfter, LayerRowsAfterProps};
use vapors_platform::{App, Frame, Instant};
use vapors_signals::Signal;
use vapors_text::FontSystem;

const SIZE: u32 = 160;

/// Mounts one of the fixture's pages under `body` with its `marked`
/// signal, returning the mounted component.
type Mount = fn(&Rc<RefCell<Document>>, NodeId, Signal<bool>) -> Box<dyn Any>;

fn draw(app: &mut ElementsApp, gpu: &Gpu) -> Vec<u8> {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("layer rows target"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let (adapter, device, queue) = (&gpu.adapter, &gpu.device, &gpu.queue);
    app.frame(&Frame {
        adapter,
        device,
        queue,
        texture: &texture,
        index: 0,
        scale_factor: 1.,
        now: Instant::now(),
        resumed: false,
    });
    assert_eq!(
        app.failure().get(),
        None,
        "the app failed drawing the frame; its message names the cause"
    );
    read_rgba8(device, queue, &texture)
}

/// Marks the page `mount` makes on, off and on again, each frame drawn
/// by one app held to a full draw of the same state.
fn toggled_frames_match_full_draws(mount: Mount) {
    // Given
    let gpu = gpu();
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let body = doc.borrow().body();
    let marked = Signal::new(false);
    let _rows = mount(&doc, body, marked);
    let mut app = ElementsApp::new(doc.clone());
    draw(&mut app, &gpu);

    for on in [true, false, true] {
        // When
        marked.set(on);
        let frame = draw(&mut app, &gpu);
        let walks = doc.borrow().update_counts().order_walks;
        doc.borrow_mut().forget_kept();
        app = ElementsApp::new(doc.clone());
        let full = draw(&mut app, &gpu);

        // Then
        assert_eq!(walks, 0, "marked {on}: paint order was walked, not spliced");
        assert!(
            frame == full,
            "marked {on}: the frame differs from a full draw"
        );
    }
}

#[test]
fn gpu_badges_put_in_and_taken_out_match_full_draws() {
    toggled_frames_match_full_draws(|doc, body, marked| {
        Box::new(LayerRows::mount(doc, body, LayerRowsProps { marked }))
    });
}

#[test]
fn gpu_badges_put_in_after_the_tags_and_taken_out_match_full_draws() {
    toggled_frames_match_full_draws(|doc, body, marked| {
        Box::new(LayerRowsAfter::mount(
            doc,
            body,
            LayerRowsAfterProps { marked },
        ))
    });
}
