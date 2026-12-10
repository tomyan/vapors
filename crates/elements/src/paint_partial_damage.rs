//! The damage a repaint in place (`paint_partial.rs`) writes on its
//! paint (`damage.rs`): the slots it changes read before their parts
//! are dropped, shifted or painted again, and read again after, unless
//! the update declines.

use rustc_hash::FxHashSet;
use vapors_scene::Rect;

use crate::changed_slots::ChangedSlots;
use crate::damage::{Damage, DamageDecline, Scenes, read_ink};
use crate::frames::{Frames, LaneBands};
use crate::kept_box::BoxFrom;
use crate::kept_order::KeptOrder;
use crate::kept_shift::Shift;
use crate::paint::PaintInput;
use crate::paint_frames::FramesUpdate;
use crate::painted::Painted;

/// What a repaint has read of its damage so far.
pub(crate) struct DamageRead {
    replaced: Option<u64>,
    declined: Option<DamageDecline>,
    rects: Vec<Rect>,
    /// The frames of the children taken out of lanes whose band this
    /// damage holds: their parts' old ink lay inside it.
    banded_out: FxHashSet<usize>,
}

impl DamageRead {
    /// The start of a repaint from `last` to `started`: declined when no
    /// paint is kept or the canvas or scale changed.
    // Exact: any change of scale repaints every box.
    #[allow(clippy::float_cmp)]
    pub(crate) fn of(last: Option<&Painted>, started: &Painted, changed: &ChangedSlots) -> Self {
        let declined = match last {
            None => Some(DamageDecline::NoKeptPaint),
            Some(_) if changed.every => Some(DamageDecline::NoKeptPaint),
            Some(p) if p.canvas != started.canvas || p.scale != started.scale => {
                Some(DamageDecline::CanvasOrScale)
            }
            Some(_) => None,
        };
        Self {
            replaced: last.map(Painted::revision),
            declined,
            rects: Vec::new(),
            banded_out: FxHashSet::default(),
        }
    }

    /// Declines when a scroll frame moved: its items' old places are not
    /// read (the frames now hold the new ones). A framed lane whose base
    /// changed or whose rows `started` elsewhere damages its clip before
    /// and after (`frames_lane_band.rs`), or declines.
    pub(crate) fn moved(
        &mut self,
        frames: &Frames,
        (update, changed): (&FramesUpdate, &ChangedSlots),
    ) {
        if update.scroll_moved {
            self.declined = self.declined.or(Some(DamageDecline::FramesMoved));
        }
        if self.declined.is_some() {
            return;
        }
        match frames.lane_bands(&update.rebased, &changed.started) {
            Ok(bands) => self.banded(bands, &changed.lane_removed),
            Err(reason) => self.declined = Some(reason),
        }
    }

    /// A debug build's record of the paint about to change, for
    /// `damage_check::assert_covered`; `None` once declined or in a
    /// release build.
    fn snapshot(&self, painted: &Painted) -> Option<crate::damage_check::Snapshot> {
        let checks = cfg!(debug_assertions) && self.declined.is_none();
        checks.then(|| crate::damage_check::Snapshot::of(painted))
    }

    /// Reads the parts about to be dropped, shifted or painted again:
    /// the slots painted `again`, shifted, freed, and past `len`.
    /// Declines when one names a frame this paint no longer holds (its
    /// scroll container went): its old place is not known. Returns the
    /// debug build's record of the paint before (`snapshot`).
    pub(crate) fn before(
        &mut self,
        painted: &Painted,
        (again, shifts): (&[(usize, BoxFrom)], &[Shift]),
        changed: &ChangedSlots,
        len: usize,
    ) -> Option<crate::damage_check::Snapshot> {
        if self.declined.is_some() {
            return None;
        }
        let again = again.iter().map(|(slot, _)| *slot);
        let shifted = shifts.iter().map(|shift| shift.slot);
        let freed = changed.freed.iter().map(|(slot, _)| *slot);
        let past = len..painted.kept_boxes.len();
        let slots: Vec<_> = (again.chain(shifted).chain(freed).chain(past))
            .map(|slot| (slot, Scenes::Whole))
            .collect();
        self.read(painted, &slots);
        self.snapshot(painted)
    }

    /// Takes `bands` as damage, and the children `lane_removed` from
    /// their lanes as read: their parts' old ink lay inside them.
    fn banded(&mut self, bands: LaneBands, lane_removed: &[(usize, usize)]) {
        let banded = |out: &&(usize, usize)| bands.containers.contains(&out.1);
        self.banded_out = lane_removed
            .iter()
            .filter(banded)
            .map(|out| out.0)
            .collect();
        self.rects.extend(bands.rects);
    }

    /// Reads the ink of `slots`, declining when a frame is gone, but for
    /// a part of a child taken out of a banded lane (`banded_out`).
    fn read(&mut self, painted: &Painted, slots: &[(usize, Scenes)]) {
        let banded = |&&(slot, _): &&(usize, Scenes)| self.in_band(painted, slot);
        let slots: Vec<_> = slots.iter().filter(|s| !banded(s)).copied().collect();
        if !read_ink(painted, &slots, &mut self.rects) {
            self.declined = Some(DamageDecline::FramesMoved);
        }
    }

    /// Whether `slot`'s kept parts are in the frame of a child taken out
    /// of a lane whose band this damage holds, a frame that is gone.
    fn in_band(&self, painted: &Painted, slot: usize) -> bool {
        let Some(Some(kept)) = painted.kept_boxes.get(slot) else {
            return false;
        };
        let frame = kept.from.frame;
        self.banded_out.contains(&frame) && painted.frames.get(frame).is_none()
    }

    /// Reads the `thumbs` about to be painted again, before or after.
    pub(crate) fn thumbs(&mut self, painted: &Painted, thumbs: &[usize]) {
        if self.declined.is_some() {
            return;
        }
        let slots: Vec<_> = thumbs.iter().map(|&slot| (slot, Scenes::Thumbs)).collect();
        self.read(painted, &slots);
    }

    /// Reads the parts painted `again` and `shifted`, now in place, and
    /// the `thumbs` painted again.
    pub(crate) fn after(
        &mut self,
        painted: &Painted,
        (again, shifted): (&[usize], &[usize]),
        thumbs: &[usize],
    ) {
        if self.declined.is_some() {
            return;
        }
        let slots: Vec<_> = (again.iter().chain(shifted))
            .map(|&slot| (slot, Scenes::Whole))
            .collect();
        self.read(painted, &slots);
        self.thumbs(painted, thumbs);
    }

    /// The repaint's damage, declined when the order was walked or the
    /// scene holds live content.
    pub(crate) fn finish(
        self,
        (painted, order): (&Painted, &KeptOrder),
        input: &PaintInput<'_>,
    ) -> Damage {
        let live =
            painted.slabs.surfaces.live() > 0 || input.shapes.borrow().cache.has_live_shapes();
        let declined = self.declined.or_else(|| {
            [
                (order.walks.declined.is_some(), DamageDecline::OrderWalked),
                (live, DamageDecline::LiveContent),
            ]
            .into_iter()
            .find_map(|(declines, reason)| declines.then_some(reason))
        });
        Damage {
            revision: crate::hover_records::epoch(),
            replaced: self.replaced,
            rects: declined.map_or(Ok(self.rects), Err),
            live,
        }
    }
}
