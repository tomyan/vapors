//! A painter's frames (`painter.rs`): the whole target cleared and
//! drawn, drawn over what it holds, or only damage regions of a
//! retained image (`retained_frame.rs`), each as one frame of the kept
//! batches, clip and transform entries.

use vapors_elements::Painted;
use vapors_renderer::{Samples, Target, clear_target};
use vapors_scene::Scissor;

use super::cover::Cover;
use super::{DrawOverError, PaintError, ScenePainter, Use, attached};

impl ScenePainter {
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
    /// view: a retained image is made only for single-sample targets,
    /// which the assert holds it to. No regions paint nothing. A region
    /// with a cover in `covers` (from [`ScenePainter::covers`], by place)
    /// draws the quad and shadow batches under its occluder in its strips
    /// only.
    pub(crate) fn paint_regions(
        &mut self,
        target: &Target<'_>,
        painted: &Painted,
        (regions, covers): (&[Scissor], &[Option<Cover>]),
    ) -> Result<(), PaintError> {
        assert!(
            self.multisampled.samples() == Samples::One,
            "paint_regions draws one sample only; retained_frame::eligible must refuse a multisampled painter before an image is retained"
        );
        if regions.is_empty() {
            self.count_nothing_painted();
            return Ok(());
        }
        self.multisampled.begin_frame();
        self.paint_within(target, painted, (&within(target, regions), covers))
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
        self.paint_within(target, painted, (std::slice::from_ref(target), &[]))
    }

    /// One frame of `painted` on `target`, drawn inside each of `within`
    /// (`target` cut to a scissor, or `target` whole).
    fn paint_within(
        &mut self,
        target: &Target<'_>,
        painted: &Painted,
        (within, covers): (&[Target<'_>], &[Option<Cover>]),
    ) -> Result<(), PaintError> {
        assert!(
            covers.is_empty() || covers.len() == within.len(),
            "{} covers for {} regions: give none, or one a region by place \
             (ScenePainter::covers); reproduce with `cargo xtask test`",
            covers.len(),
            within.len()
        );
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
            .and_then(|()| self.paint_runs((within, covers), painted));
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

/// `target` cut to each of `regions`.
pub(super) fn within<'t>(target: &Target<'t>, regions: &[Scissor]) -> Vec<Target<'t>> {
    (regions.iter())
        .map(|&r| Target {
            scissor: Some(r),
            ..*target
        })
        .collect()
}
