//! Where a list's rows must have their boxes: the viewport, where they
//! are drawn, and the boxes that clip the list's y, inside which a
//! point outside the viewport still hits what is under it
//! (`Painted::hit` takes any point).

use vapors_dom::NodeId;

use super::Rows;
use crate::painted::Painted;

/// A span down the page, in the paint's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Window {
    pub(super) top: f32,
    pub(super) bottom: f32,
}

impl Window {
    /// Every row: what is answered when a clip's box is not known.
    const ALL: Self = Self {
        top: f32::NEG_INFINITY,
        bottom: f32::INFINITY,
    };

    /// Whether a box from `top` to `bottom` meets the window.
    pub(super) fn meets(self, top: f32, bottom: f32) -> bool {
        top < self.bottom && bottom > self.top
    }
}

impl Rows {
    /// The span in which `list`'s rows are built, `painted` the paint
    /// that places its clips and `height` the viewport's: the span
    /// that holds both the viewport and what every clip shows (the
    /// clips' boxes intersected), or the viewport alone when the clips
    /// show nothing together. Every row when a clip has no box.
    pub(super) fn window(&self, painted: &Painted, list: NodeId, height: f32) -> Window {
        let Some(clips) = self.clips.get(&list) else {
            return Window::ALL;
        };
        let mut clip = Window::ALL;
        for node in clips {
            let Some(rect) = painted.own_border_box(*node) else {
                return Window::ALL;
            };
            clip.top = clip.top.max(rect.y);
            clip.bottom = clip.bottom.min(rect.y + rect.height);
        }
        if clip.bottom <= clip.top {
            // nothing shows through the clips: the viewport alone
            return Window {
                top: 0.0,
                bottom: height,
            };
        }
        Window {
            top: clip.top.min(0.0),
            bottom: clip.bottom.max(height),
        }
    }
}
