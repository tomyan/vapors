//! What an [`ElementsApp`] frame draws and how (`retained_frame.rs`):
//! whole on its target, whole into the retained image, or only damage
//! regions of it, each cleared and painted again.

use vapors_elements::{Document, Painted};
use vapors_platform::{Frame, Instant};
use vapors_renderer::{FrameEncoder, Target};

use super::ElementsApp;
use super::frame_phases::size_of;
use crate::damage_regions::Draw;
use crate::painter::{Cover, PaintError, ScenePainter};
use crate::retained_frame::RetainedFrame;

impl ElementsApp {
    /// What this frame draws (`retained_frame.rs`): the target keeps a
    /// retained image when it is single-sample and copyable and no tooltip
    /// shows at `now`.
    pub(super) fn begin_draw(
        &mut self,
        frame: &Frame<'_>,
        encoder: &FrameEncoder,
        (document, now): (&Document, Instant),
    ) -> Draw {
        let eligible = crate::retained_frame::eligible(self.samples, frame.texture.usage())
            && self.input.tooltip(document, now).is_none();
        let next = eligible
            .then(|| crate::hover_damage::Snapshot::capture(document))
            .flatten();
        let size = size_of(frame);
        (self.retained).begin((next, eligible), frame, encoder, (document, size))
    }
}

/// Paints `draw` on `target`: whole, or each region cleared then painted.
pub(super) fn paint_draw(
    draw: Draw,
    (scene_painter, retained): (&mut ScenePainter, &mut RetainedFrame),
    target: &Target<'_>,
    painted: &Painted,
) -> Result<(), PaintError> {
    let Draw::Regions(regions) = draw else {
        return scene_painter.draw(target, painted);
    };
    let covers = scene_painter.covers(target, painted, &regions);
    retained.clear_regions(target, &Cover::cleared(&regions, &covers));
    scene_painter.paint_regions(target, painted, (&regions, &covers))
}
