//! Paint damage: the device-pixel rects that cover every pixel a
//! repaint can have changed since the paint it replaced
//! ([`Painted::damage_since`]), or why it cannot say. A repaint that
//! keeps the last paint in place (`paint_partial.rs`) knows each slot
//! whose parts it paints again, shifts, drops or whose thumbs it paints;
//! the rects are those slots' ink before and after, where ink is each
//! item's `Item::bounds` (the bound the painter culls a scissored draw
//! with) on the page, under its clip. A paint order change needs no
//! rect of its own: the splice puts in or takes out only boxes it paints
//! or drops, so a redraw of their rects draws what lies under and over
//! them in the new order. A debug build checks the rects against the
//! scenes before and after (`damage_check.rs`).

use vapors_scene::Rect;

use crate::kept_box::KeptBox;
use crate::painted::Painted;

/// Why a repaint's damage is unknown, so the renderer draws in full
/// (`UpdateCounts::damage_decline`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DamageDecline {
    /// No paint was kept: the first paint, or every box changed.
    NoKeptPaint,
    /// The canvas colour or the scale changed, which shows everywhere.
    CanvasOrScale,
    /// The paint order was walked afresh (the splice declined, named in
    /// `UpdateCounts::splice_decline`): a box restacked can move content
    /// it does not paint above or below other content.
    OrderWalked,
    /// A scroll frame's shift or clip moved: every item in it moved.
    FramesMoved,
    /// Framed lane rows started elsewhere.
    LanesMoved,
    /// The scene holds a live surface or a runtime shape, which change
    /// without a repaint.
    LiveContent,
}

/// A paint's revision, the revision it replaced, its rects since that
/// one or why they are unknown, and whether it holds live content.
#[derive(Clone, Debug)]
pub(crate) struct Damage {
    pub(crate) revision: u64,
    pub(crate) replaced: Option<u64>,
    pub(crate) rects: Result<Vec<Rect>, DamageDecline>,
    /// The scene holds content whose pixels change with no update (a
    /// live `gpu-surface`, a runtime shape): no revision of it can be
    /// known unchanged.
    pub(crate) live: bool,
}

impl Default for Damage {
    fn default() -> Self {
        Self {
            revision: crate::hover_records::epoch(),
            replaced: None,
            rects: Err(DamageDecline::NoKeptPaint),
            live: false,
        }
    }
}

impl Painted {
    /// This paint's revision, which a renderer keeps with the image it
    /// drew from this paint and later gives to [`Painted::damage_since`].
    /// An update that keeps the last paint whole keeps its revision.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.damage.revision
    }

    /// Device-pixel rects covering every pixel that can differ from the
    /// image drawn from revision `drawn`: `Some` of an empty list when
    /// `drawn` is this paint's revision (nothing changed), the rects
    /// when this paint replaced `drawn`, else `None` (unknown: draw in
    /// full), as when a paint in between was not drawn or the repaint
    /// declined ([`DamageDecline`], in `UpdateCounts`). Always `None`
    /// for a paint with live content (a `gpu-surface`, a runtime shape),
    /// whose pixels change with no update.
    #[must_use]
    pub fn damage_since(&self, drawn: u64) -> Option<&[Rect]> {
        if self.damage.live {
            return None;
        }
        if drawn == self.damage.revision {
            return Some(&[]);
        }
        let replaced = self.damage.replaced == Some(drawn);
        replaced
            .then(|| self.damage.rects.as_deref().ok())
            .flatten()
    }
}

/// Which of a kept box's scenes to read.
#[derive(Clone, Copy)]
pub(crate) enum Scenes {
    /// The box's own parts, outline and thumbs.
    Whole,
    /// Its thumbs only (painted again without the box).
    Thumbs,
}

/// The ink of `slots` in `painted`: one rect per slot and scene read
/// that has any, on the page in device pixels, appended to `rects`.
/// False, with the rest unread, when a slot's frame is not held.
pub(crate) fn read_ink(
    painted: &Painted,
    slots: &[(usize, Scenes)],
    rects: &mut Vec<Rect>,
) -> bool {
    for &(slot, scenes) in slots {
        let Some(Some(kept)) = painted.kept_boxes.get(slot) else {
            continue;
        };
        if painted.frames.get(kept.from.frame).is_none() {
            return false;
        }
        rects.extend(slot_ink(painted, kept, scenes));
    }
    true
}

/// The union of `kept`'s items' ink in `scenes`, if any.
fn slot_ink(painted: &Painted, kept: &KeptBox, scenes: Scenes) -> Option<Rect> {
    let read = match scenes {
        Scenes::Whole => [
            Some(&kept.own.scene),
            Some(kept.outline()),
            Some(kept.thumb()),
        ],
        Scenes::Thumbs => [Some(kept.thumb()), None, None],
    };
    read.into_iter()
        .flatten()
        .flat_map(|scene| scene.items().iter().zip(scene.clips()))
        .filter_map(|(item, clip)| item_ink(painted, kept.from.frame, item, clip))
        .reduce(Rect::union)
}

/// `item`'s ink on the page under `clip`, `None` when the clip hides it.
pub(crate) fn item_ink(
    painted: &Painted,
    frame: usize,
    item: &vapors_scene::Item,
    clip: Option<vapors_scene::Clip>,
) -> Option<Rect> {
    let (item, clip) = painted.frames.item(frame, item, clip);
    let ink = item.bounds();
    let ink = clip.map_or(ink, |c| ink.intersection(c.bounds().grown(1.)));
    (!ink.is_empty()).then_some(ink)
}
