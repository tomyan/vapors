//! The dashboard drawn after each compare click equals the same state
//! drawn whole: the frames whose paint order the splice edits
//! (`compare_splice.rs`) draw the same bytes as a full draw, on, off and
//! on again. The full draw is the same document with everything it keeps
//! between updates forgotten (`Document::forget_kept`), drawn by a new
//! app, so the pointer's hover and the switch's focus are the same in
//! both.

use vapors_app::ElementsApp;
use vapors_elements::Document;
use vapors_gpu_harness::{Gpu, gpu, read_rgba8};
use vapors_platform::{App, Frame, Instant};

use super::behaviour_top::centre_of;
use crate::app::{Mounted, mount};

/// Orders mounted: enough to fill the window below the chart, fewer than
/// the benchmark's 3000 to keep the test cheap; the splice does not
/// depend on the count.
const ROWS: usize = 30;
/// The spec's window (`dashboard::WINDOW`), in device pixels at scale 1.
const SIZE: (u32, u32) = (1280, 800);

fn target(gpu: &Gpu) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("compare pixels target"),
        size: wgpu::Extent3d {
            width: SIZE.0,
            height: SIZE.1,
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
    })
}

/// One frame of `app` into a new target; its pixels.
fn draw(app: &mut ElementsApp, gpu: &Gpu) -> Vec<u8> {
    let texture = target(gpu);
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
        "the frame failed; its message names the cause"
    );
    read_rgba8(device, queue, &texture)
}

/// The document drawn whole by a new app, after forgetting what it kept;
/// its pixels and the app, which the next step draws with.
fn full_draw(mounted: &Mounted, gpu: &Gpu) -> (Vec<u8>, ElementsApp) {
    mounted.document.borrow_mut().forget_kept();
    let mut app = ElementsApp::new(mounted.document.clone());
    (draw(&mut app, gpu), app)
}

/// A click on the compare switch, laid out by the last frame.
fn click_compare(mounted: &Mounted) {
    let point = centre_of(mounted, "switch", 0);
    Document::pointer_moved(&mounted.document, point);
    Document::pointer_pressed(&mounted.document, point);
    Document::pointer_released(&mounted.document, point);
}

#[test]
fn gpu_compare_frames_equal_full_draws_on_off_and_on_again() {
    // Given: the dashboard drawn once, compare off
    let gpu = gpu();
    let mounted = mount(ROWS);
    let mut app = ElementsApp::new(mounted.document.clone());
    draw(&mut app, &gpu);

    for step in ["on", "off", "on again"] {
        // When
        click_compare(&mounted);
        let frame = draw(&mut app, &gpu);
        let counts = mounted.document.borrow().update_counts();
        let (full, fresh_app) = full_draw(&mounted, &gpu);
        app = fresh_app;

        // Then
        assert_eq!(
            (counts.order_walks, counts.order_splices),
            (0, 1),
            "compare {step} was not spliced: {counts:#?}"
        );
        assert!(
            frame == full,
            "compare {step}: the frame differs from a full draw"
        );
    }
}
