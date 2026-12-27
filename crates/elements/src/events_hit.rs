//! What the last painted update says is under a point: the element
//! hit, its cursor, and `:hover` following a layout change.

use vapors_css::tree::States;
use vapors_dom::NodeId;

use super::Point;
use crate::document::Document;

/// What a hit test found under the resting pointer: an element or none.
struct Tested(Option<NodeId>);

impl Document {
    /// The cursor over `point` in the last painted update: the hit
    /// element's, or the default arrow over nothing or before the first.
    #[must_use]
    pub fn cursor(&self, point: Point) -> crate::Cursor {
        let Some(painted) = self.painted.as_ref() else {
            return crate::Cursor::Default;
        };
        self.hit_for("cursor", point)
            .map_or(crate::Cursor::Default, |node| self.cursor_of(painted, node))
    }

    /// The element `point` hits in the last painted update, or `None`
    /// before the first, after a refused one, or where the element hit
    /// has been removed since (review-v77, H1). Over a `gpu-surface`
    /// with a watched scene, the scene anchor the scene answers
    /// (`Dom::watch_hits`), or the surface where it answers none.
    #[must_use]
    pub fn hit(&self, point: Point) -> Option<NodeId> {
        self.hit_for("hit", point)
    }

    /// [`Document::hit`], `query` named where an id is refused.
    fn hit_for(&self, query: &str, point: Point) -> Option<NodeId> {
        let painted = self.painted.as_ref()?;
        let element = painted.hit(point).filter(|node| self.contains(*node))?;
        // a node-free instance's descendant (E712 R3) is no surface
        if self.arena.reserved_of(element, query).is_some() {
            return Some(element);
        }
        Some(self.scene_hit(painted, element, point).unwrap_or(element))
    }

    /// After an update: the element under the pointer's last position may
    /// have changed with the layout, so `:hover` follows it (the next
    /// update shows it) without an event. Tested only when a hit the
    /// update changed could move it (`HitsChanged`, M11); else the hover
    /// stands, as it does while an element holds the mouse capture
    /// (`hover_capturing`, review-v222 M2).
    pub(crate) fn rehover_in(&mut self, painted: &crate::painted::Painted) {
        // a watched scene's hits moved under the pointer (`hits_moved`);
        // taken first, so a flag set while the pointer was away is spent
        let moved = self.scene_hits.moved.take();
        if let Some(tested) = self.hover_under(painted, moved) {
            self.move_hover(tested);
        }
    }

    /// [`Self::rehover_in`] the last paint, where it is kept.
    pub(crate) fn rehover_kept(&mut self) {
        let moved = self.scene_hits.moved.take();
        let tested = match self.painted.as_ref() {
            Some(painted) => self.hover_under(painted, moved),
            None => None,
        };
        if let Some(tested) = tested {
            self.move_hover(tested);
        }
    }

    /// What `painted` puts under the resting pointer, where the hover
    /// is tested: `None` where it stands untested.
    fn hover_under(
        &self,
        painted: &crate::painted::Painted,
        moved: bool,
    ) -> Option<Tested> {
        let point = self.pointer.position?;
        if self.mouse_captured() {
            return None;
        }
        let may_move = painted
            .hits_changed
            .may_move_hover(point, self.pointer.hovered);
        if !moved && !may_move {
            return None;
        }
        let element = painted.hit(point).filter(|node| self.contains(*node));
        let under = |element| self.scene_hit(painted, element, point).unwrap_or(element);
        Some(Tested(element.map(under)))
    }

    /// Counts a tested hover and moves it to what was found.
    fn move_hover(&mut self, Tested(target): Tested) {
        self.counts.hovers_tested += 1;
        if target != self.pointer.hovered {
            self.set_flag_chain(States::HOVER, target);
            self.pointer.hovered = target;
        }
    }

    /// Whether an element still in the document holds the mouse
    /// capture, so `:hover` stays on it (`events_capture.rs`).
    fn mouse_captured(&self) -> bool {
        self.captured(super::capture::MOUSE)
            .capture
            .is_some_and(|node| self.contains(node))
    }
}
