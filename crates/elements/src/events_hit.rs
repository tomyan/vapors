//! What the last painted update says is under a point: the element
//! hit, its cursor, and `:hover` following a layout change.

use vapors_css::tree::States;
use vapors_dom::NodeId;

use super::Point;
use crate::document::Document;
use crate::painted::Painted;

impl Document {
    /// The cursor over `point` in the last painted update: the hit
    /// element's, or the default arrow over nothing or before the first.
    #[must_use]
    pub fn cursor(&self, point: Point) -> crate::Cursor {
        let Some(painted) = self.painted.as_ref() else {
            return crate::Cursor::Default;
        };
        self.hit(point)
            .map_or(crate::Cursor::Default, |node| self.cursor_of(painted, node))
    }

    /// The element `point` hits in the last painted update, or `None`
    /// before the first, after a refused one, or where the element hit
    /// has been removed since (review-v77, H1). Over a `gpu-surface`
    /// with a watched scene, the scene anchor the scene answers
    /// (`Dom::watch_hits`); where it answers none, the surface, or, for
    /// a surface whose `pointer-events` is `none`, what is painted below
    /// it.
    #[must_use]
    pub fn hit(&self, point: Point) -> Option<NodeId> {
        self.target_at(self.painted.as_ref()?, point).0
    }

    /// The target at `point` in `painted`, and the surfaces that passed
    /// the pointer on above it. The hits holding the point are asked
    /// from the last painted. One that takes the pointer is the target,
    /// or the anchor its scene answers (`scene_hit`); when its element
    /// has been removed since, the test ends with no target. A surface's
    /// that does not take it (`Painted::takes_pointer`) is the target only
    /// as the anchor its scene answers: where the scene answers none, over
    /// its border, with no scene watched and when it has been removed,
    /// the hit below is asked.
    fn target_at(&self, painted: &Painted, point: Point) -> (Option<NodeId>, Vec<NodeId>) {
        let mut passed = Vec::new();
        for element in painted.held(point) {
            let live = self.contains(element);
            if painted.takes_pointer(element) {
                let anchor = live.then(|| self.scene_hit(painted, element, point));
                return (anchor.map(|anchor| anchor.unwrap_or(element)), passed);
            }
            if !live {
                continue;
            }
            self.assert_passes_pointer(element);
            let anchor = self.scene_hit(painted, element, point);
            if anchor.is_some() {
                return (anchor, passed);
            }
            passed.push(element);
        }
        (None, passed)
    }

    /// Panics unless `element`, whose hit was painted with no cursor, is
    /// a `gpu-surface`: only a surface that does not take the pointer
    /// keeps such a hit (`paint_own.rs`). Any other element's would give
    /// the pointer to what is below it without a word.
    fn assert_passes_pointer(&self, element: NodeId) {
        assert!(
            crate::surfaces::is_surface(&self.arena, element),
            "{} has a hit and painted no cursor, and is no gpu-surface: every element that \
             takes the pointer paints its cursor with its hit (paint_own.rs, paint_inline.rs), \
             and `Painted::takes_pointer` reads it; paint the cursor where this hit is \
             pushed; reproduce with `cargo xtask test`",
            crate::check::describe(&self.arena, element)
        );
    }

    /// The pointer, at `point`, hovers what it hits in the last painted
    /// update: `:hover` moves when the target changed; the target.
    pub(crate) fn hover_at(&mut self, point: Point) -> Option<NodeId> {
        let hit = self
            .painted
            .as_ref()
            .map(|painted| self.target_at(painted, point));
        self.set_hover(hit.unwrap_or_default())
    }

    /// `:hover` goes to `target` when it is not there; the surfaces that
    /// passed the pointer on to it are kept, so a mesh that moves under
    /// a pointer resting below such a surface tests the hover again
    /// (`scene_hits.rs` `pointer_over_scene`).
    fn set_hover(&mut self, (target, passed): (Option<NodeId>, Vec<NodeId>)) -> Option<NodeId> {
        if target != self.pointer.hovered {
            self.set_flag_chain(States::HOVER, target);
            self.pointer.hovered = target;
        }
        self.pointer.passed = passed;
        target
    }

    /// After an update: the element under the pointer's last position may
    /// have changed with the layout, so `:hover` follows it (the next
    /// update shows it) without an event. Tested only when a hit the
    /// update changed could move it (`HitsChanged`, M11); else the hover
    /// stands, as it does while an element holds the mouse capture
    /// (`hover_capturing`, review-v222 M2).
    pub(crate) fn rehover_in(&mut self, painted: &Painted) {
        // a watched scene's hits moved under the pointer (`hits_moved`);
        // taken first, so a flag set while the pointer was away is spent
        let moved = self.scene_hits.moved.take();
        let Some(point) = self.pointer.position else {
            return;
        };
        if self.mouse_captured() {
            return;
        }
        if !moved
            && !painted
                .hits_changed
                .may_move_hover(point, self.pointer.hovered)
        {
            return;
        }
        self.counts.hovers_tested += 1;
        let hit = self.target_at(painted, point);
        self.set_hover(hit);
    }

    /// Whether an element still in the document holds the mouse
    /// capture, so `:hover` stays on it (`events_capture.rs`).
    fn mouse_captured(&self) -> bool {
        self.captured(super::capture::MOUSE)
            .capture
            .is_some_and(|node| self.contains(node))
    }
}
