//! An [`ElementsApp`](crate::ElementsApp)'s retained frame: a
//! single-sample image of the last frame drawn, the paint revision it
//! shows, the last hover snapshot and the saved unhovered pixels of the
//! hovered row (`hover_damage.rs`). A frame redraws only a hover move's
//! rows or the paint's damage (`damage_regions.rs`) when it can. Every
//! frame that is not eligible releases it.

use vapors_elements::Document;
use vapors_platform::Frame;
use vapors_renderer::FrameEncoder;
use vapors_scene::{Color, Scissor, Size};

use crate::WholeReason;
use crate::damage_regions::{self, Draw};
use crate::hover_damage::{Saved, Snapshot};
use crate::region_clear::RegionClear;

#[path = "retained_frame_image.rs"]
mod image;
pub(crate) use image::eligible;

#[derive(Default)]
pub(crate) struct RetainedFrame {
    images: Option<Images>,
    saved: Option<Saved>,
    previous: Option<Snapshot>,
    restored: bool,
    /// The revision of the paint the retained image shows.
    drawn: Option<u64>,
    /// The region clear's pipeline and the format it was made for, kept
    /// while the image is released so a resize makes none.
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

impl RetainedFrame {
    /// Readies the retained image for a frame: releases it when the frame's
    /// target is not `eligible`, else fits it to the target and says
    /// what to draw. A move from the last drawn paint certified as a
    /// hover move (`next`) repaints the hover rows; else the paint's
    /// damage since the revision drawn last (`damage_regions.rs`); else
    /// the whole image.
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
        if self.fit(frame, painted.canvas()) {
            // new images match no earlier paint
            (self.previous, self.saved, self.drawn) = (None, None, None);
        }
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

    #[cfg(test)]
    /// Whether an image is held, a row's pixels are saved, and the last
    /// frame restored the row the pointer left.
    pub(crate) fn state(&self) -> (bool, bool, bool) {
        (self.images.is_some(), self.saved.is_some(), self.restored)
    }
}
