//! An [`ElementsApp`](crate::ElementsApp)'s retained backing: a
//! single-sample image of the last frame drawn, the paint revision it
//! shows, the last hover snapshot and the saved unhovered pixels of the
//! hovered row (`hover_damage.rs`). A frame redraws only a hover move's
//! rows or the paint's damage (`damage_regions.rs`) when it can. Every
//! frame that is not eligible releases it.

use vapors_elements::Document;
use vapors_platform::Frame;
use vapors_renderer::{FrameEncoder, Target};
use vapors_scene::{Color, Scissor, Size};

use crate::WholeReason;
use crate::damage_regions::{self, Draw};
use crate::hover_damage::{Saved, Snapshot, copy, origin};
use crate::region_clear::RegionClear;

#[derive(Default)]
pub(crate) struct HoverBacking {
    images: Option<Images>,
    saved: Option<Saved>,
    previous: Option<Snapshot>,
    restored: bool,
    /// The revision of the paint the retained image shows.
    drawn: Option<u64>,
    /// The region clear's pipeline and the format it was made for, kept
    /// while the backing is released so a resize makes none.
    clearer: Option<(wgpu::TextureFormat, RegionClear)>,
    /// The regions the last frame drew, `None` when it drew whole.
    #[cfg(test)]
    last_regions: Option<Vec<Scissor>>,
}

/// The retained image and the canvas colour it was made for.
struct Images {
    retained: wgpu::Texture,
    clear: Color,
}

impl HoverBacking {
    /// Readies the backing for a frame: releases it when the frame's
    /// target is not `eligible`, else fits it to the target and says
    /// what to draw. A move from the last drawn paint certified as a
    /// hover move (`next`) repaints the hover rows; else the paint's
    /// damage since the revision drawn last (`damage_regions.rs`); else
    /// the whole backing.
    pub(crate) fn begin(
        &mut self,
        (next, eligible): (Option<Snapshot>, bool),
        frame: &Frame<'_>,
        encoder: &FrameEncoder,
        (document, size): (&Document, Size),
    ) -> Draw {
        self.restored = false;
        if !eligible {
            let clearer = self.clearer.take();
            *self = Self {
                clearer,
                ..Self::default()
            };
            return Draw::Direct;
        }
        let painted = document
            .painted()
            .expect("a frame is drawn only from a painted document");
        self.fit(frame, painted.canvas());
        // set again by `shown` only once the frame has painted: a frame
        // that fails leaves the image's revision unknown
        let drawn = self.drawn.take();
        // the hover path keeps its snapshot and saved row before the
        // frame paints; it is safe only because a failed frame ends the
        // loop (`App::frame` returns `Next::Exit`), so no frame follows
        let draw = match self.hover_region(next, frame, encoder, (document, size)) {
            Some(region) => Draw::Regions(vec![region]),
            None => drawn
                .and_then(|revision| painted.damage_since(revision))
                .map_or(Draw::Whole(WholeReason::DamageUnknown), |rects| {
                    damage_regions::of(rects, size)
                }),
        };
        #[cfg(test)]
        {
            self.last_regions = match &draw {
                Draw::Regions(regions) => Some(regions.clone()),
                Draw::Direct | Draw::Whole(_) => None,
            };
        }
        draw
    }

    /// Records that the retained image now shows the paint at
    /// `revision`: called once the frame drawn into it has painted.
    pub(crate) fn shown(&mut self, revision: u64) {
        if self.images.is_some() {
            self.drawn = Some(revision);
        }
    }

    #[cfg(test)]
    /// The regions the last frame drew, `None` when it drew whole.
    pub(crate) fn last_regions(&self) -> Option<&[Scissor]> {
        self.last_regions.as_deref()
    }

    /// The region to repaint when the move from the last hover snapshot
    /// to `next` is certified, readying the saved row's pixels.
    fn hover_region(
        &mut self,
        next: Option<Snapshot>,
        frame: &Frame<'_>,
        encoder: &FrameEncoder,
        (document, size): (&Document, Size),
    ) -> Option<Scissor> {
        let Some(next) = next else {
            (self.previous, self.saved) = (None, None);
            return None;
        };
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

    /// Clears `regions` of the retained image, which `target` draws
    /// into, to the canvas colour.
    pub(crate) fn clear_regions(&mut self, target: &Target<'_>, regions: &[Scissor]) {
        let clear = self
            .images
            .as_ref()
            .expect("regions are only returned with a backing")
            .clear;
        let format = self.retained().expect("fitted").format();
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
        (self.previous, self.saved, self.drawn) = (None, None, None);
        self.images = Some(Images {
            retained: image(frame),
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
