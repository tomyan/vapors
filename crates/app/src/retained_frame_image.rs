//! The retained frame's image (`retained_frame.rs`): whether a target
//! can keep one, making it to fit the target and canvas, clearing its
//! damage regions, and presenting it to the frame's target.

use vapors_platform::Frame;
use vapors_renderer::{FrameEncoder, Target};
use vapors_scene::{Color, Scissor};

use super::{Images, RetainedFrame};
use crate::hover_damage::{copy, origin};
use crate::region_clear::RegionClear;

/// Whether a target drawn at `samples` with `usage` can keep a retained
/// image: single-sample, and copyable into.
pub(crate) fn eligible(samples: vapors_renderer::Samples, usage: wgpu::TextureUsages) -> bool {
    samples == vapors_renderer::Samples::One && usage.contains(wgpu::TextureUsages::COPY_DST)
}

impl RetainedFrame {
    /// The image to draw into instead of the frame's target, while retained.
    pub(crate) fn image(&self) -> Option<&wgpu::Texture> {
        self.images.as_ref().map(|i| &i.retained)
    }

    /// Clears `regions` of the retained image, which `target` draws
    /// into, to the canvas colour.
    pub(crate) fn clear_regions(&mut self, target: &Target<'_>, regions: &[Scissor]) {
        let clear = self
            .images
            .as_ref()
            .expect("regions are only returned with a backing")
            .clear;
        let format = self.image().expect("fitted").format();
        let clearer = match self.clearer.take() {
            Some((made, clearer)) if made == format => clearer,
            _ => RegionClear::new(target.device, format),
        };
        let clearer = &mut self.clearer.insert((format, clearer)).1;
        clearer.clear(target, regions, clear);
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

    /// Makes new images when there are none or the target's size, format
    /// or the canvas colour changed; new images match no earlier paint.
    pub(super) fn fit(&mut self, frame: &Frame<'_>, clear: Color) {
        let target = frame.texture;
        let fits = self.images.as_ref().is_some_and(|i| {
            i.retained.size() == target.size()
                && i.retained.format() == target.format()
                && i.clear == clear
        });
        if fits {
            return;
        }
        (self.previous, self.saved, self.drawn) = (None, None, None);
        self.images = Some(Images {
            retained: made_for(frame),
            clear,
        });
    }
}

fn made_for(frame: &Frame<'_>) -> wgpu::Texture {
    frame.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("retained frame"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_307_requires_single_sample_copyable_target() {
        use vapors_renderer::Samples;
        let usage = wgpu::TextureUsages::COPY_DST;
        assert!(eligible(Samples::One, usage));
        assert!(!eligible(Samples::Four, usage));
        assert!(!eligible(
            Samples::One,
            wgpu::TextureUsages::RENDER_ATTACHMENT
        ));
    }
}
