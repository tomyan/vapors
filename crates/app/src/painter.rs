//! Drawing an update: clear to the canvas colour (or, drawing over what
//! the target holds, not), then each run of the scene's items with the
//! pipeline for its kind, in painting order, moved by its scroll frame's
//! shift, under the run's clip moved the same way and cut to the frame's
//! clip as a scissor. Items that paint nothing inside the target under their clip
//! are culled when the scene is batched; a run clipped to nothing is not
//! drawn, though its surfaces are refused as they would be in view.

use vapors_elements::Painted;
use vapors_renderer::{
    ClosedFormPipeline, ImagePipeline, MeshEntries, MeshPipeline, PassFormat, QuadPipeline,
    Samples, ShadowPipeline, Target, clear_target,
};
use vapors_scene::Scissor;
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

    /// Clears `target` to the canvas colour and draws the scene over it.
    ///
    /// # Errors
    ///
    /// [`PaintError`] when a glyph, a `gpu-surface` or a shape cannot be
    /// drawn; the frame is then incomplete.
    pub fn draw(&mut self, target: &Target<'_>, painted: &Painted) -> Result<(), PaintError> {
        self.multisampled.begin_frame();
        let multisampled = self.multisampled.view_for(target, Use::Clear);
        let target = attached(*target, multisampled.as_ref());
        clear_target(&target, painted.canvas());
        self.paint(&target, painted)
    }

    /// Paints the single-sample target inside each of the `regions` the
    /// caller cleared, as one frame: every batch that meets a region is
    /// drawn under that region's scissor, and what the frame keeps is
    /// released once, after all of them, so no region's draws read an
    /// entry another gave back. Unlike `draw`, it takes no multisampled
    /// view: the hover backing is made only for single-sample targets,
    /// which the assert holds it to. No regions paint nothing.
    pub(crate) fn paint_restored_regions(
        &mut self,
        target: &Target<'_>,
        painted: &Painted,
        regions: &[Scissor],
    ) -> Result<(), PaintError> {
        assert!(
            self.multisampled.samples() == Samples::One,
            "paint_restored_regions draws one sample only; hover_damage::eligible must refuse a multisampled painter before a backing is kept"
        );
        if regions.is_empty() {
            self.count_nothing_painted();
            return Ok(());
        }
        self.multisampled.begin_frame();
        let within: Vec<Target<'_>> = (regions.iter())
            .map(|&r| Target {
                scissor: Some(r),
                ..*target
            })
            .collect();
        self.paint_within(target, painted, &within)
    }

    /// Draws the scene over what `target` already holds, with no clear
    /// and no canvas colour: where no element paints, the target is
    /// left as it was. For a document over an app's own drawing.
    ///
    /// Each call is one frame for the bytes kept between frames
    /// (`painter_kept.rs`): draw a second document with a painter of its
    /// own, or each call writes every batch the other released.
    ///
    /// # Errors
    ///
    /// [`DrawOverError::CanvasBackground`], drawing nothing, when `html`
    /// or `body` sets a background: it is the canvas's, which drawing
    /// over never paints. [`DrawOverError::Multisampled`], drawing
    /// nothing, from a 4-sample painter: its 4x texture holds nothing of
    /// what the target holds to draw over. As [`ScenePainter::draw`]
    /// otherwise.
    pub fn draw_over(
        &mut self,
        target: &Target<'_>,
        painted: &Painted,
    ) -> Result<(), DrawOverError> {
        if let Some(from) = painted.canvas_from() {
            return Err(DrawOverError::CanvasBackground(from));
        }
        if self.multisampled.samples() == Samples::Four {
            return Err(DrawOverError::Multisampled);
        }
        self.multisampled.begin_frame();
        let _ = self.multisampled.view_for(target, Use::Clear);
        self.paint(target, painted).map_err(DrawOverError::Paint)
    }

    /// Each run of the scene, in order, under its clip, after taking
    /// the document's new run-time shapes. A refused frame
    /// still ends the surfaces' frame: those it did not paint are inactive.
    /// It drops no texture, and its counts hold the bind groups still kept.
    /// Every frame releases the kept bytes of the batches it did not draw.
    fn paint(&mut self, target: &Target<'_>, painted: &Painted) -> Result<(), PaintError> {
        self.paint_within(target, painted, std::slice::from_ref(target))
    }

    /// One frame of `painted` on `target`, drawn inside each of `within`
    /// (`target` cut to a scissor, or `target` whole).
    fn paint_within(
        &mut self,
        target: &Target<'_>,
        painted: &Painted,
        within: &[Target<'_>],
    ) -> Result<(), PaintError> {
        self.begin_counts();
        self.atlas.begin_frame();
        self.textures.begin_frame();
        self.surfaces.begin_frame();
        self.kept.begin_frame();
        self.transforms.begin_frame();
        self.clips.begin_frame();
        let taken = self.shapes.take_from(painted, &mut self.mesh_entries);
        let uploaded = self.shapes.upload(&mut self.mesh_entries, target);
        self.counts.shape_bytes_uploaded = uploaded.buffer_bytes;
        self.counts.meshes += uploaded;
        let runs = taken
            .map_err(PaintError::Shape)
            .and_then(|()| self.paint_runs(within, painted));
        self.surfaces.end_frame();
        if runs.is_ok() {
            self.textures.end_frame();
        }
        self.release_undrawn(target.queue);
        self.multisampled.release_undrawn();
        self.end_counts();
        runs
    }
}

#[path = "painter_clips.rs"]
mod clips;
#[path = "painter_counts.rs"]
mod counts;
#[path = "painter_kept.rs"]
mod kept;
#[path = "painter_multisampled.rs"]
mod multisampled;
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
