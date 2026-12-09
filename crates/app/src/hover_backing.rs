//! An [`ElementsApp`](crate::ElementsApp)'s retained hover backing: a
//! single-sample image of the last frame drawn while the pointer was on a
//! hover-fill site, the paint it was drawn from, and the saved unhovered
//! pixels of the hovered row (`hover_damage.rs`). Every frame that is not
//! eligible releases it.

use vapors_elements::Document;
use vapors_platform::Frame;
use vapors_renderer::FrameEncoder;
use vapors_scene::{Color, Scissor, Size};

use crate::hover_damage::{Saved, Snapshot, copy, origin};

#[derive(Default)]
pub(crate) struct HoverBacking {
    images: Option<Images>,
    saved: Option<Saved>,
    previous: Option<Snapshot>,
    restored: bool,
}

/// The retained image and a same-sized image of the canvas colour,
/// copied over a region before it is repainted.
struct Images {
    retained: wgpu::Texture,
    canvas: wgpu::Texture,
    clear: Color,
}

impl HoverBacking {
    /// Readies the backing for a frame whose hover snapshot is `next`:
    /// releases it when `None`, else fits it to the frame's target and
    /// returns the region to repaint when the move from the last drawn
    /// paint is certified. `None` with a backing: draw it whole.
    pub(crate) fn begin(
        &mut self,
        next: Option<Snapshot>,
        frame: &Frame<'_>,
        encoder: &FrameEncoder,
        (document, size): (&Document, Size),
    ) -> Option<Scissor> {
        self.restored = false;
        let Some(next) = next else {
            *self = Self::default();
            return None;
        };
        let painted = document.painted();
        let canvas = painted
            .expect("a snapshot is captured only from a painted document")
            .canvas();
        self.fit(frame, canvas);
        let previous = self.previous.replace(next);
        let next = self.previous.as_ref().expect("replaced above");
        let Some(transition) = previous.and_then(|p| p.transition(next, document, size)) else {
            self.saved = None;
            return None;
        };
        let back = &self.images.as_ref().expect("fitted above").retained;
        let (region, restored) = transition.prepare(&mut self.saved, frame.device, encoder, back);
        self.restored = restored;
        Some(region)
    }

    /// The image to draw into instead of the frame's target, while retained.
    pub(crate) fn retained(&self) -> Option<&wgpu::Texture> {
        self.images.as_ref().map(|i| &i.retained)
    }

    /// Clears `region` of the retained image to the canvas colour.
    pub(crate) fn clear_region(&self, encoder: &FrameEncoder, region: Scissor) {
        let images = self
            .images
            .as_ref()
            .expect("a region is only returned with a backing");
        let at = origin(region);
        copy(
            encoder,
            (&images.canvas, at),
            (&images.retained, at),
            region,
        );
    }

    /// Copies the retained image to the frame's target, while retained.
    pub(crate) fn present(&self, encoder: &FrameEncoder, target: &wgpu::Texture) {
        let Some(images) = &self.images else { return };
        let size = images.retained.size();
        let whole = Scissor {
            x: 0,
            y: 0,
            width: size.width,
            height: size.height,
        };
        copy(
            encoder,
            (&images.retained, origin(whole)),
            (target, origin(whole)),
            whole,
        );
    }

    #[cfg(test)]
    /// Whether a backing is held, a row's pixels are saved, and the last
    /// frame restored the row the pointer left.
    pub(crate) fn state(&self) -> (bool, bool, bool) {
        (self.images.is_some(), self.saved.is_some(), self.restored)
    }

    /// Makes new images when there are none or the target's size, format
    /// or the canvas colour changed; new images match no earlier paint.
    fn fit(&mut self, frame: &Frame<'_>, clear: Color) {
        let target = frame.texture;
        let fits = self.images.as_ref().is_some_and(|i| {
            i.retained.size() == target.size()
                && i.retained.format() == target.format()
                && i.clear == clear
        });
        if fits {
            return;
        }
        self.previous = None;
        self.saved = None;
        let canvas = image(frame);
        vapors_renderer::clear_view(
            frame.device,
            frame.queue,
            &canvas.create_view(&wgpu::TextureViewDescriptor::default()),
            clear,
        );
        self.images = Some(Images {
            retained: image(frame),
            canvas,
            clear,
        });
    }
}

fn image(frame: &Frame<'_>) -> wgpu::Texture {
    frame.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hover retained"),
        size: frame.texture.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: frame.texture.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
