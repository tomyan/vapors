//! Retained hover pixels and the retained image's lifetime through a real [`ElementsApp`] frame.
use crate::ElementsApp;
use std::{cell::RefCell, rc::Rc};
use vapors_dom::{Dom, StyleKey, Winners};
use vapors_elements::Document;
use vapors_gpu_harness::{Gpu, gpu, read_rgba8};
use vapors_platform::{App, Frame, Instant};
use vapors_text::FontSystem;

static ROW: StyleKey = StyleKey {
    site: "hover-test:1",
    scope: None,
    tag: "div",
    classes: &["row"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: Winners::Unanalysed,
};

fn fixture(hinted: bool) -> (Rc<RefCell<Document>>, ElementsApp) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("test.css", "body { margin: 0; } .row { width: 32px; height: 12px; margin-bottom: 8px; background-color: blue; } .row:hover { background-color: red; }").unwrap();
    let body = doc.body();
    for _ in 0..3 {
        let row = doc.create_keyed_element(&ROW);
        if hinted {
            doc.hint_hover_fill(row);
        }
        doc.append(body, row);
    }
    let doc = Rc::new(RefCell::new(doc));
    let app = ElementsApp::new(doc.clone());
    (doc, app)
}

pub(crate) fn draw(app: &mut ElementsApp, gpu: &Gpu, size: u32) -> Vec<u8> {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hover test surface"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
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
    app.frame(&Frame {
        adapter: &gpu.adapter,
        device: &gpu.device,
        queue: &gpu.queue,
        texture: &texture,
        index: 0,
        scale_factor: 1.,
        now: Instant::now(),
        resumed: false,
    });
    assert_eq!(app.failure().get(), None);
    read_rgba8(&gpu.device, &gpu.queue, &texture)
}
/// `doc` drawn whole: everything it keeps between updates forgotten,
/// by a new app, which holds no retained image to draw damage into.
pub(crate) fn full_draw(doc: &Rc<RefCell<Document>>, gpu: &Gpu, size: u32) -> Vec<u8> {
    doc.borrow_mut().forget_kept();
    draw(&mut ElementsApp::new(doc.clone()), gpu, size)
}

#[test]
fn gpu_hover_frames_equal_full_draws_across_restore_resize_and_exit() {
    // Given
    let gpu = gpu();
    let (candidate_doc, mut candidate) = fixture(true);
    let (full_doc, _) = fixture(false);
    assert_eq!(
        draw(&mut candidate, &gpu, 80),
        full_draw(&full_doc, &gpu, 80)
    );
    // When and then: (an image held, a row saved, the left row restored);
    // off the rows the image stays, for the paint's damage
    for (y, size, expected) in [
        (6., 80, (true, false, false)),
        (26., 80, (true, true, false)),
        (46., 80, (true, true, true)),
        (46., 64, (true, false, false)),
        (58., 64, (true, false, false)),
    ] {
        for doc in [&candidate_doc, &full_doc] {
            Document::pointer_moved(doc, [8., y]);
        }
        let pixels = draw(&mut candidate, &gpu, size);
        assert_eq!(candidate.retained_frame_state(), expected, "pointer y={y}");
        assert!(
            pixels == full_draw(&full_doc, &gpu, size),
            "full draw differs at pointer y={y}"
        );
    }
}

#[test]
fn gpu_a_resize_that_moves_the_hover_draws_its_new_image_whole() {
    // Given: the hover moved from the first row to the second, whose
    // unhovered pixels are saved, at 80 px
    let gpu = gpu();
    let (candidate_doc, mut candidate) = fixture(true);
    let (full_doc, _) = fixture(false);
    draw(&mut candidate, &gpu, 80);
    for y in [6., 26.] {
        for doc in [&candidate_doc, &full_doc] {
            Document::pointer_moved(doc, [8., y]);
        }
        draw(&mut candidate, &gpu, 80);
    }
    assert_eq!(candidate.retained_frame_state(), (true, true, false));

    // When: one frame both resizes and moves the hover to the next row
    for doc in [&candidate_doc, &full_doc] {
        Document::pointer_moved(doc, [8., 46.]);
    }
    let pixels = draw(&mut candidate, &gpu, 64);

    // Then: the new image keeps nothing of the old one's hover or
    // revision, so the frame draws whole and equals a full draw
    assert_eq!(candidate.last_regions(), None);
    assert_eq!(candidate.retained_frame_state(), (true, false, false));
    assert!(
        pixels == full_draw(&full_doc, &gpu, 64),
        "full draw differs"
    );
}

#[test]
fn gpu_four_sample_hover_keeps_using_full_draws() {
    // Given
    let gpu = gpu();
    let (doc, app) = fixture(true);
    let mut app = app.with_samples(vapors_renderer::Samples::Four);
    draw(&mut app, &gpu, 80);

    // When
    Document::pointer_moved(&doc, [8., 6.]);
    let first = draw(&mut app, &gpu, 80);
    Document::pointer_moved(&doc, [8., 26.]);
    let second = draw(&mut app, &gpu, 80);

    // Then
    assert_ne!(first, second);
    assert_eq!(app.retained_frame_state(), (false, false, false));
}
