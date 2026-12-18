//! Drawing an update: clear to the canvas colour (or, drawing over what
//! the target holds, not), then each run of the scene's items with the
//! pipeline for its kind, in painting order, moved by its scroll frame's
//! shift, under the run's clip moved the same way and cut to the frame's
//! clip as a scissor. Items that paint nothing inside the target under their clip
//! are culled when the scene is batched; a run clipped to nothing is not
//! drawn, though its surfaces are refused as they would be in view.

use vapors_renderer::{
    ClosedFormPipeline, ImagePipeline, MeshEntries, MeshPipeline, PassFormat, QuadPipeline,
    ShadowPipeline,
};
use vapors_text::{AtlasConfig, GlyphAtlas, TextPipeline};

use crate::shape_store::ShapeStore;

/// The pipelines and glyph atlas for one target format.
pub struct ScenePainter {
    shadows: ShadowPipeline,
    quads: QuadPipeline,
    closed_forms: ClosedFormPipeline,
    meshes: MeshPipeline,
    mesh_entries: MeshEntries,
    shapes: ShapeStore,
    text: TextPipeline,
    atlas: GlyphAtlas,
    images: ImagePipeline,
    /// The format its pipelines draw into.
    format: wgpu::TextureFormat,
    textures: Textures,
    surfaces: Surfaces,
    kept: KeptGpu,
    /// The frames' and lane parts' entries in the transform table that
    /// every pipeline but the mesh pipeline reads.
    transforms: transforms::Transforms,
    clips: clips::Clips,
    /// Where each batch was drawn last frame (`painter_places.rs`).
    places: places::BatchPlaces,
    /// Its 4x colour textures, at 4 samples.
    multisampled: Multisampled,
    counts: FrameCounts,
    /// Tests only: every batch drawn under the whole target, so the clip
    /// table alone cuts what is on it (`painter_frame_clips_tests.rs`).
    #[cfg(test)]
    scissor_widened: bool,
}

impl ScenePainter {
    /// Pipelines for targets of `format`: `Rgba8Unorm` or `Bgra8Unorm`,
    /// the formats its shaders write sRGB-encoded values for (as the
    /// platform's surfaces are).
    ///
    /// The glyph atlas is sized for the device:
    /// `AtlasConfig::for_max_texture_side` of its
    /// `max_texture_dimension_2d`.
    ///
    /// # Errors
    ///
    /// [`NewPainterError::Format`] for any other format, whose colours
    /// would come out wrong: an sRGB format encodes twice, a float format
    /// holds encoded values as linear ones. [`NewPainterError::Atlas`]
    /// when the device's side is zero.
    pub fn new(
        device: &wgpu::Device,
        pass: impl Into<PassFormat>,
    ) -> Result<Self, NewPainterError> {
        let side = device.limits().max_texture_dimension_2d;
        Self::with_atlas(device, pass, AtlasConfig::for_max_texture_side(side))
    }

    /// As [`new`](Self::new), with the glyph atlas sized by `atlas`.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new); [`NewPainterError::Atlas`] when the device
    /// cannot hold `atlas`'s pages (`AtlasConfig::checked`).
    pub fn with_atlas(
        device: &wgpu::Device,
        pass: impl Into<PassFormat>,
        atlas: AtlasConfig,
    ) -> Result<Self, NewPainterError> {
        let pass = errors::supported_samples(pass.into(), device.features())?;
        let format = pass.format;
        if !SUPPORTED.contains(&format) {
            return Err(UnsupportedFormat(format).into());
        }
        let atlas = GlyphAtlas::new(atlas.checked(device.limits().max_texture_dimension_2d)?);
        Ok(Self {
            shadows: ShadowPipeline::new(device, pass),
            quads: QuadPipeline::new(device, pass),
            closed_forms: ClosedFormPipeline::new(device, pass),
            meshes: MeshPipeline::new(device, pass),
            mesh_entries: MeshEntries::new(device),
            shapes: ShapeStore::with_buffer_limit(device.limits().max_buffer_size),
            text: TextPipeline::new(device, pass, &atlas),
            atlas,
            images: ImagePipeline::new(device, pass),
            format,
            textures: Textures::default(),
            surfaces: Surfaces::default(),
            kept: KeptGpu::default(),
            transforms: transforms::Transforms::new(device),
            clips: clips::Clips::new(device),
            places: places::BatchPlaces::default(),
            multisampled: Multisampled::new(pass),
            counts: FrameCounts::default(),
            #[cfg(test)]
            scissor_widened: false,
        })
    }

    /// The shapes the scene's shape items name, to register tables in.
    pub fn shapes_mut(&mut self) -> &mut ShapeStore {
        &mut self.shapes
    }
}

#[path = "painter_clips.rs"]
mod clips;
#[path = "painter_counts.rs"]
mod counts;
#[path = "painter_cover.rs"]
mod cover;
pub(crate) use cover::Cover;
#[path = "painter_kept.rs"]
mod kept;
#[path = "painter_multisampled.rs"]
mod multisampled;
#[path = "painter_paint.rs"]
mod paint;
use multisampled::{Multisampled, Use, attached};
#[path = "painter_places.rs"]
mod places;
#[path = "painter_region.rs"]
mod region;
#[path = "painter_rows.rs"]
mod rows;
#[path = "painter_runs.rs"]
mod runs;
#[path = "painter_transforms.rs"]
mod transforms;
use kept::KeptGpu;
#[cfg(debug_assertions)]
#[path = "painter_kept_check.rs"]
mod kept_check;
pub use counts::FrameCounts;
#[path = "painter_images.rs"]
mod images;
#[path = "painter_start.rs"]
mod start;
#[path = "painter_text.rs"]
mod text;
#[path = "painter_tooltip.rs"]
mod tooltip;
use images::Textures;
#[path = "painter_errors.rs"]
mod errors;
pub use errors::{
    DrawOverError, MountError, NewPainterError, PaintError, SUPPORTED, UnsupportedFormat,
};
#[path = "painter_surface_state.rs"]
mod surface_state;
pub use surface_state::SurfaceState;
#[path = "painter_surfaces.rs"]
mod surfaces;
use surfaces::Surfaces;
// For the root `gpu_` test module (the tier split needs a gpu_ id).
#[cfg(test)]
pub(crate) use surfaces::{SCOPE_DEADLINE, wants_frame_around_a_pending_scope};

#[cfg(test)]
#[path = "painter_tests.rs"]
mod tests;
