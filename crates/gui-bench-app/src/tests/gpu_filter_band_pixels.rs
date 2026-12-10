//! The dashboard's filter and sort clicks draw only their damage (entry
//! 321, slice 5): the orders list is a framed lane that clips its rows
//! with rounded corners, so hiding or showing refunded orders once drew
//! the whole window (`FramesMoved`). Each such frame now draws regions
//! and changes no pixel outside its damage (`Painted::damage_since`).
//! Sorting still draws whole (`OrderWalked`: a reorder is outside the
//! slice). Every frame equals a full draw of the same state.

use vapors_app::{Drew, ElementsApp};
use vapors_elements::{DamageDecline, Document};
use vapors_gpu_harness::{Gpu, gpu, read_rgba8};
use vapors_platform::{App, Frame, Instant};
use vapors_scene::Rect;

use crate::app::{Mounted, mount};

/// Orders mounted: enough that the list is a framed lane (checked) and
/// fills the window below the chart, far fewer than the benchmark's 3000.
const ROWS: usize = 120;
const SIZE: (u32, u32) = (1280, 800);
/// The benchmark's points (runner/src/dashboard.rs): "Refunded" and the
/// amount column's sort header.
const FILTER: [f32; 2] = [949., 384.];
const SORT: [f32; 2] = [264. + 848. + 90., 552. + 22.];

fn draw(app: &mut ElementsApp, gpu: &Gpu) -> Vec<u8> {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("filter band target"),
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
        "the frame failed; its message names the cause"
    );
    read_rgba8(device, queue, &texture)
}

fn click(mounted: &Mounted, point: [f32; 2]) {
    Document::pointer_moved(&mounted.document, point);
    Document::pointer_pressed(&mounted.document, point);
    Document::pointer_released(&mounted.document, point);
}

/// The first pixel changed outside every rect of `damage`, each grown
/// out to whole pixels as the renderer's scissors are.
fn outside(before: &[u8], after: &[u8], damage: &[Rect]) -> Option<(usize, usize)> {
    let width = SIZE.0 as usize;
    let inside = |x: usize, y: usize| {
        #[allow(clippy::cast_precision_loss)] // pixel coordinates are small
        let (x, y) = (x as f32, y as f32);
        damage
            .iter()
            .any(|r| x + 1.0 > r.left && x < r.right && y + 1.0 > r.top && y < r.bottom)
    };
    let pairs = before
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.as_chunks::<4>().0)
        .enumerate();
    pairs
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| (i % width, i / width))
        .find(|&(x, y)| !inside(x, y))
}

#[test]
fn gpu_filter_and_sort_frames_draw_only_their_damage() {
    // Given: the dashboard drawn once, every status shown
    let gpu = gpu();
    let mounted = mount(ROWS);
    let mut app = ElementsApp::new(mounted.document.clone());
    let mut before = draw(&mut app, &gpu);

    for (step, point, banded) in [
        ("hide", FILTER, true),
        ("show", FILTER, true),
        ("hide again", FILTER, true),
        ("sort", SORT, false),
    ] {
        // When
        let drawn = mounted
            .document
            .borrow()
            .painted()
            .expect("painted")
            .revision();
        click(&mounted, point);
        let after = draw(&mut app, &gpu);

        // Then
        let doc = mounted.document.borrow();
        let counts = doc.update_counts();
        assert!(
            counts.lanes_framed > 0,
            "{step}: the orders list is not framed: {counts:#?}"
        );
        let drew = app.frame_counts().drew;
        if banded {
            let damage = doc.painted().expect("painted").damage_since(drawn);
            assert_drew_inside(step, (drew, damage), (&before, &after));
        } else {
            assert!(matches!(drew, Drew::Whole(_)), "{step}: drew {drew:?}");
            assert_eq!(
                counts.damage_decline,
                Some(DamageDecline::OrderWalked),
                "{step}: {counts:#?}"
            );
        }
        drop(doc);
        mounted.document.borrow_mut().forget_kept();
        let full = draw(&mut ElementsApp::new(mounted.document.clone()), &gpu);
        assert!(after == full, "{step}: the frame differs from a full draw");
        app = ElementsApp::new(mounted.document.clone());
        before = draw(&mut app, &gpu);
    }
}

/// Asserts the frame `step` drew regions and changed no pixel from
/// `before` to `after` outside `damage`.
fn assert_drew_inside(
    step: &str,
    (drew, damage): (Drew, Option<&[Rect]>),
    (before, after): (&[u8], &[u8]),
) {
    assert!(
        matches!(drew, Drew::Regions(n) if n > 0),
        "{step}: drew {drew:?}"
    );
    let damage = damage.expect("known damage");
    assert_eq!(
        outside(before, after, damage),
        None,
        "{step}: a pixel changed outside {damage:?}"
    );
}
