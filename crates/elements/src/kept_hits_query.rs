//! A hit test through the kept hits (`kept_hits.rs`): only the frames
//! that can show at its point are asked (`Frames::meeting`), and a debug
//! build holds the answer to testing every hit.

use vapors_dom::NodeId;

use super::{FramedHit, KeptHits, holds};
use crate::frames::Frames;
use crate::layout::BoxRect;
use crate::paint_labels::Label;

/// The padding box and radii of a box that rounds its content, by slot.
pub(crate) type Rounding<'a> = &'a dyn Fn(usize) -> Option<(BoxRect, [f32; 4])>;

impl KeptHits {
    /// The last hit in painting order whose rect on the page holds
    /// `[x, y]` (its left and top edges, not its right and bottom),
    /// among the frames that can show there.
    /// A hit under a rounded clip holds it only inside that clip's
    /// rounded padding box, which `rounding` gives by the box's slot
    /// (`kept_clips.rs` `Clips::rounding`).
    pub(crate) fn hit(
        &self,
        point: [f32; 2],
        frames: &Frames,
        rounding: Rounding<'_>,
    ) -> Option<NodeId> {
        let (found, _) = self.hit_counted(point, frames, rounding);
        if cfg!(debug_assertions) {
            self.assert_hit_as_scanned(point, (frames, rounding), found);
        }
        found
    }

    /// The element of every hit holding `point`, the last painted first:
    /// what a hit test walks when the topmost may pass the pointer on (a
    /// `gpu-surface` that does not take it, `events_hit.rs`). An element
    /// with several hits there is named once for each. A debug build
    /// holds the answer to testing every hit (`assert_held_as_scanned`).
    pub(crate) fn held(
        &self,
        point: [f32; 2],
        frames: &Frames,
        rounding: Rounding<'_>,
    ) -> Vec<NodeId> {
        let scale = frames.scale();
        let [x, y] = point.map(|v| v * scale);
        let view = vapors_scene::Rect::new(x, y, x + 1.0, y + 1.0);
        let lists = frames.meeting(view).into_iter();
        let tested = lists
            .filter_map(|frame| self.by_frame.get(&frame))
            .flatten();
        let found = self.last_painted_first(tested, point, (frames, rounding));
        if cfg!(debug_assertions) {
            self.assert_held_as_scanned(point, (frames, rounding), &found);
        }
        found
    }

    /// Panics, naming the point and both answers, when `found`, through
    /// the frames that can show at `point`, is not what testing every
    /// hit finds, or its first is not the hit test's own answer
    /// (`hit_counted`), which `Painted::hit` takes before it walks these.
    /// O(hits), in a debug build only.
    fn assert_held_as_scanned(
        &self,
        point: [f32; 2],
        (frames, rounding): (&Frames, Rounding<'_>),
        found: &[NodeId],
    ) {
        let every = self.by_frame.values().flatten();
        let scanned = self.last_painted_first(every, point, (frames, rounding));
        assert_eq!(
            found, scanned,
            "the hits at {point:?} through the frames that can show there are {found:?}, \
             testing every hit finds {scanned:?}: Frames::meeting misses a frame holding a \
             hit (frames_nested.rs, frames_lane.rs); reproduce with `cargo xtask test`"
        );
        let top = self.hit_counted(point, frames, rounding).0;
        assert_eq!(
            found.first().copied(),
            top,
            "the first of the hits at {point:?}, last painted first, is not the hit test's \
             answer {top:?}: `last_painted_first` orders hits otherwise than `hit_counted` \
             takes the last (kept_hits_query.rs); reproduce with `cargo xtask test`"
        );
    }

    /// The elements of those of `hits` that hold `point`, by label, the
    /// last first; hits of one label in the order `max_by_key` takes
    /// them (`hit_counted`): the later first.
    fn last_painted_first<'a>(
        &self,
        hits: impl Iterator<Item = &'a (Label, FramedHit)>,
        point: [f32; 2],
        within: (&Frames, Rounding<'_>),
    ) -> Vec<NodeId> {
        let mut holding: Vec<&(Label, FramedHit)> = hits
            .filter(|hit| self.holds_at(hit, point, within))
            .collect();
        // stable, so the reverse puts a label's later hit first
        holding.sort_by_key(|&&(label, _)| label);
        let nodes = holding.into_iter().rev();
        nodes.map(|&(_, (_, (node, _)))| node).collect()
    }

    /// Whether `hit` holds `point` on the page: its rect holds the point;
    /// its element's rounded border box, when it is that element's own
    /// hit, and the rounded clips it is under meet the point's 1x1 px hit
    /// square (`clip_rounded::meets_pixel`, as Chromium).
    fn holds_at(
        &self,
        &(label, (frame, (node, rect))): &(Label, FramedHit),
        point: [f32; 2],
        (frames, rounding): (&Frames, Rounding<'_>),
    ) -> bool {
        if !holds(&frames.hit(frame, rect), point) || !frames.round_holds(frame, point) {
            return false;
        }
        if !self.in_own_shape((label, frame, node), point, frames) {
            return false;
        }
        let Some(&slot) = self.rounded.get(&label) else {
            return true;
        };
        let (padding, radii) = rounding(slot).unwrap_or_else(|| {
            panic!(
                "label {label}'s hits are under the rounded clip of box slot {slot}, which rounds \
                 nothing (kept_clips.rs `rounding`); reproduce with `cargo xtask test`"
            )
        });
        crate::clip_rounded::meets_pixel(frames.on_page(frame, padding), radii, point)
    }

    /// Whether `point`'s hit square meets the rounded border box of
    /// `node`'s hit at `label` in `frame`; true when its border box is
    /// square. Panics when
    /// the label's shape is another element's: an element's part holds
    /// its own hit alone (`paint_own.rs`; an inline element's hits are its
    /// text run's part's, which has no shape).
    fn in_own_shape(
        &self,
        (label, frame, node): (Label, usize, NodeId),
        point: [f32; 2],
        frames: &Frames,
    ) -> bool {
        let Some(&(shaped, border_box, radii)) = self.shaped.get(&label) else {
            return true;
        };
        assert_eq!(
            shaped, node,
            "label {label}'s rounded border box is {shaped:?}'s, but it holds {node:?}'s hit: an \
             element's part holds its own hit alone (paint_own.rs); reproduce with `cargo xtask test`"
        );
        let on_page = frames.on_page(frame, border_box);
        crate::clip_rounded::meets_pixel(on_page, radii, point)
    }

    /// Panics, naming the point and both answers, when `found`, through
    /// the frames that can show at `point`, is not the answer of testing
    /// every hit (`kept_hits_check` for hits, as `kept_batches_check` is
    /// for culling). O(hits), in a debug build only.
    fn assert_hit_as_scanned(
        &self,
        point: [f32; 2],
        (frames, rounding): (&Frames, Rounding<'_>),
        found: Option<NodeId>,
    ) {
        let every = self.by_frame.values().flatten();
        let holding = every.filter(|hit| self.holds_at(hit, point, (frames, rounding)));
        let scanned = holding
            .max_by_key(|&&(label, _)| label)
            .map(|(_, (_, (node, _)))| *node);
        assert_eq!(
            found, scanned,
            "the hit test at {point:?} through the frames that can show there found {found:?}, \
             testing every hit finds {scanned:?}: Frames::meeting misses a frame holding a hit \
             (frames_nested.rs, frames_lane.rs); reproduce with `cargo xtask test`"
        );
    }

    /// `hit`, and how many hits it tested: those of the frames that can
    /// show at `point`, not every frame's.
    pub(super) fn hit_counted(
        &self,
        point: [f32; 2],
        frames: &Frames,
        rounding: Rounding<'_>,
    ) -> (Option<NodeId>, usize) {
        let scale = frames.scale();
        let [x, y] = point.map(|v| v * scale);
        let view = vapors_scene::Rect::new(x, y, x + 1.0, y + 1.0);
        let lists = frames.meeting(view).into_iter();
        let tested: Vec<&(Label, FramedHit)> = lists
            .filter_map(|frame| self.by_frame.get(&frame))
            .flatten()
            .collect();
        let holding = tested
            .iter()
            .filter(|hit| self.holds_at(hit, point, (frames, rounding)));
        let found = holding.max_by_key(|&&&(label, _)| label);
        (found.map(|(_, (_, (node, _)))| *node), tested.len())
    }
}
