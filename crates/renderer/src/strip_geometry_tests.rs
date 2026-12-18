//! GPU tier: a box cut to its band (`quads.wgsl` `drawn_rect`) draws the
//! same bytes as the same box rasterised over its whole rect. The quad
//! shader takes a fragment's pixel from its centre (`local_pixel`), so
//! how the geometry is cut does not change a fragment's value; a pixel
//! interpolated over the smaller triangles rounds differently and moves
//! a byte here. Every quad of `fast_paths_items.rs` is drawn through the
//! shipped shader and through the same source with the cut taken out,
//! plainly and kept under clips in translated frames and rows, on an
//! opaque target and a translucent one.

use vapors_gpu_harness::gpu;

use crate::QuadPipeline;
use crate::fast_paths_items::quads;
use crate::fast_paths_tests::{Drawn, OPAQUE, TRANSLUCENT, first_difference, quads_drawn};
use crate::instanced::instanced_source;

/// quads.wgsl with every box rasterised over its whole rect.
fn whole_geometry() -> String {
    let shipped = include_str!("quads.wgsl");
    let cut = "let drawn = select(instance.rect, band, shift.z == 1.0);";
    assert_eq!(
        shipped.matches(cut).count(),
        1,
        "quads.wgsl no longer holds `{cut}` once; update this test"
    );
    shipped.replace(cut, "let drawn = instance.rect;")
}

#[test]
fn gpu_a_box_cut_to_its_band_draws_the_bytes_of_the_whole_box() {
    let gpu = gpu();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let whole_source = instanced_source(&whole_geometry());
    for back in [OPAQUE, TRANSLUCENT] {
        for drawn in [Drawn::Plainly, Drawn::UnderClips] {
            // Given
            let mut cut = QuadPipeline::new(&gpu.device, format);
            let mut whole = QuadPipeline::with_source(&gpu.device, format, &whole_source);

            // When
            let as_cut = quads_drawn(&gpu, &mut cut, &quads(), drawn, back);
            let as_whole = quads_drawn(&gpu, &mut whole, &quads(), drawn, back);

            // Then
            let difference = first_difference(&as_cut, &as_whole);
            assert!(
                difference.is_none(),
                "quads {drawn:?} over {back:?}: cut to their bands, boxes draw other bytes than whole (quads.wgsl `local_pixel`, `drawn_rect`): {}",
                difference.unwrap_or_default()
            );
        }
    }
}
