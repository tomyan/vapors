//! Scrolling a document (F2c S9): what wheel and touch input call.

use vapors_dom::NodeId;

use crate::document::Document;
use crate::painted::Painted;

impl Document {
    /// Scrolls by `delta` (CSS pixels; positive moves the content up and
    /// left) the innermost scroll container under `point` in the last
    /// update that can still move that way, or the next one out.
    /// Whether one moved; the next update shows it. Nothing moves before
    /// the first update.
    pub fn scroll_by(&mut self, point: [f32; 2], delta: [f32; 2]) -> bool {
        self.scroll_target(point, delta)
            .is_some_and(|container| self.scroll_node_by(container, delta))
    }

    /// The scroll container [`Document::scroll_by`] would move: the
    /// innermost under `point` that can move by `delta`, else the next
    /// one out. A touch gesture keeps the first one it moves.
    #[must_use]
    pub fn scroll_target(&self, point: [f32; 2], delta: [f32; 2]) -> Option<NodeId> {
        let painted = self.painted.as_ref()?;
        let mut element = painted.hit(point)?;
        // a node-free instance's descendant scrolls as its root does: a
        // region member is never a scroll container (it is refused one,
        // `region_style.rs`), so its chain is its root's (E712 R3). A hit
        // removed since the last update is not resolved: its painted
        // chain answers, as it did before instances
        if self.contains(element)
            && let crate::dom_keyed::instance::queries::Resolved::Reserved(descendant) =
                self.resolve(element, "scroll_target")
        {
            element = descendant.root;
        }
        self.scroll_chain(painted, element)
            .into_iter()
            .find(|container| self.scroll.can_move(*container, delta))
    }

    /// The scroll containers a scroll over `element` tries, innermost
    /// first, as of the last update. A region member has no box of its
    /// own, so it has no chain: its root's is its own, as a root neither
    /// clips nor scrolls its members (`layout/region_style.rs`).
    pub(crate) fn scroll_chain(&self, painted: &Painted, element: NodeId) -> Vec<NodeId> {
        let Some(root) = self.boxes.regions.root_of(element) else {
            return painted.order.chains.from(element);
        };
        // an empty chain also answers a node with no scroll container
        // around it, so a root that lost its box is refused, not answered
        assert!(
            self.boxes.slot_of(root).is_some(),
            "member {element:?}'s root {root:?} has no box; {}",
            crate::layout::region::held::LOST
        );
        painted.order.chains.from(root)
    }

    /// Scrolls `container` alone by `delta`, never passing it out;
    /// whether it moved.
    pub fn scroll_node_by(&mut self, container: NodeId, delta: [f32; 2]) -> bool {
        let moved = self.scroll.scroll(container, delta);
        if moved {
            self.note_scrolled(container);
        }
        moved
    }

    /// Scrolls `element` to `offset` (CSS pixels), within its range as of
    /// the last update. Whether it moved; false when it is not a scroll
    /// container.
    pub fn scroll_to(&mut self, element: NodeId, offset: [f32; 2]) -> bool {
        let Some(at) = self.scroll.get(element) else {
            return false;
        };
        let moved = self
            .scroll
            .scroll(element, [offset[0] - at[0], offset[1] - at[1]]);
        if moved {
            self.note_scrolled(element);
        }
        moved
    }

    /// Notes `container` scrolled: a change, and the a11y mirror reads
    /// the container's offset at its next take.
    fn note_scrolled(&mut self, container: NodeId) {
        self.note_change();
        self.ax.touch_node(container);
    }

    /// Shows or hides every scroll container's thumbs from the next
    /// update.
    pub fn set_thumbs_shown(&mut self, shown: bool) {
        self.set_thumb_opacity(if shown { 1.0 } else { 0.0 });
    }

    /// Draws every scroll container's thumbs at least at `opacity` (0
    /// hidden, 1 as styled; clamped, quantised to 256 steps) from the
    /// next update. A touch app sets 0 and each container's own
    /// ([`Document::set_thumb_opacity_of`]).
    pub fn set_thumb_opacity(&mut self, opacity: f32) {
        let alpha = alpha_of(opacity);
        if self.thumb_alpha != alpha {
            self.note_change();
        }
        self.thumb_alpha = alpha;
    }

    /// The opacity every container's thumbs are drawn at least at (as
    /// [`Document::set_thumb_opacity`] last set it, quantised).
    #[must_use]
    pub fn thumb_opacity(&self) -> f32 {
        f32::from(self.thumb_alpha) / 255.0
    }

    /// Draws `container`'s own thumbs at `opacity` (as
    /// [`Document::set_thumb_opacity`]) from the next update, where that
    /// is above every container's: a touch app shows a container's
    /// thumbs while it scrolls and fades them after. Ignored for an
    /// element that is not a scroll container as of the last update.
    pub fn set_thumb_opacity_of(&mut self, container: NodeId, opacity: f32) {
        // a thumb is not in the a11y tree, so the mirror is not told
        if self.scroll.set_alpha(container, alpha_of(opacity)) {
            self.note_change();
        }
    }

    /// The scroll offset of `element` (CSS pixels, unrounded) as of the
    /// last update and the scrolls since, or `None` when it is not a
    /// scroll container.
    #[must_use]
    pub fn scroll_offset(&self, element: NodeId) -> Option<[f32; 2]> {
        self.scroll.get(element)
    }
}

/// `opacity` clamped to 0..=1 in 256 steps.
fn alpha_of(opacity: f32) -> u8 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=1 first, so 0..=255"
    )]
    let alpha = (opacity.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8;
    alpha
}

#[cfg(test)]
#[path = "scrolling_member_page.rs"]
mod member_page;
#[cfg(test)]
#[path = "scrolling_member_tests.rs"]
mod member_tests;
