//! Ordinary markup with plain `:hover` CSS on its rows
//! (`ui/hover_rows.wisp`), compiled and drawn by `ElementsApp`: each
//! frame equals a full draw of the same document, and a move between
//! rows draws only the rows' regions; at the third pointer position the
//! row it left is restored and only the entered row is drawn. The full
//! draw is the same page drawn into a target the retained path refuses
//! (no `COPY_DST`).

use std::{cell::RefCell, rc::Rc};

use vapors_app::ElementsApp;
use vapors_elements::Document;
use vapors_gpu_harness::{Gpu, gpu, read_rgba8};
use vapors_hover_rows_fixture::hover_rows::{HoverRows, HoverRowsProps};
use vapors_platform::{App, Frame, Instant};
use vapors_text::FontSystem;

const SIZE: u32 = 160;
/// Each row's middle: body margin 8, rows 24 high, 8 apart.
const ROWS: [f32; 3] = [20., 52., 84.];

/// The page mounted in a new document, the app drawing it, and the
/// mounted component, which the caller keeps for the test's length.
fn page() -> (Rc<RefCell<Document>>, ElementsApp, HoverRows) {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let body = doc.borrow().body();
    let rows = HoverRows::mount(&doc, body, HoverRowsProps::default());
    let app = ElementsApp::new(doc.clone());
    (doc, app, rows)
}

/// The frame's pixels and the scene items it culled outside what it drew.
fn draw(app: &mut ElementsApp, gpu: &Gpu, retainable: bool) -> (Vec<u8>, u64) {
    let copy = if retainable {
        wgpu::TextureUsages::COPY_DST
    } else {
        wgpu::TextureUsages::empty()
    };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hover rows target"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | copy,
        view_formats: &[],
    });
    let (adapter, device, queue) = (&gpu.adapter, &gpu.device, &gpu.queue);
    let now = Instant::now();
    app.frame(&Frame {
        adapter,
        device,
        queue,
        texture: &texture,
        index: 0,
        scale_factor: 1.,
        now,
        resumed: false,
    });
    assert_eq!(
        app.failure().get(),
        None,
        "the app failed drawing the frame; its message names the cause"
    );
    (
        read_rgba8(device, queue, &texture),
        app.frame_counts().culled,
    )
}

#[test]
fn gpu_compiled_hover_rows_match_full_draws_and_draw_only_the_moved_rows() {
    // Given
    let gpu = gpu();
    let (doc, mut app, _rows) = page();
    let (full_doc, mut full, _full_rows) = page();
    assert!(
        draw(&mut app, &gpu, true).0 == draw(&mut full, &gpu, false).0,
        "the first frame differs from the full draw before any hover"
    );
    // When
    let culled = ROWS.map(|y| {
        for d in [&doc, &full_doc] {
            Document::pointer_moved(d, [40., y]);
        }
        let (pixels, culled) = draw(&mut app, &gpu, true);
        let (reference, full_culled) = draw(&mut full, &gpu, false);
        assert!(
            pixels == reference,
            "a full draw differs with the pointer at y={y}"
        );
        assert_eq!(full_culled, 0, "the reference drew in part at y={y}");
        culled
    });
    // Then: the first hover draws the paint's damage, the entered row, from the backing
    // kept since the first frame (entry 321; before it the first hover drew whole), and
    // the next repaints both moved rows. The last restores the row it left and draws the
    // entered row only, culling 4 items; with the restore disabled that frame repaints
    // both rows and culls 2 (observed: [3, 1, 4], and [3, 1, 2] with the restore
    // disabled)
    assert_eq!(culled, [3, 1, 4]);
}
