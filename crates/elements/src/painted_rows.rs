//! A deferred row's descendant read from a paint (`row_defer.rs`): it
//! has no box, so no entry in the paint's maps; its row's record
//! (`row_record.rs`), in the rows this paint shares with the document,
//! lays the row out by itself when first asked and answers from where
//! the row is painted, in the row's scroll frame.

use vapors_dom::NodeId;

use crate::layout::BoxRect;
use crate::layout::row_record::{Place, corner_of};
use crate::painted::Painted;

impl Painted {
    /// A deferred row's descendant's border box on the page; `None` for
    /// any other node, or one with no box.
    pub(crate) fn deferred_border_box(&self, node: NodeId) -> Option<BoxRect> {
        let (row, place, [x, y]) = self.deferred_place(node)?;
        let rect = BoxRect {
            x,
            y,
            width: place.size[0],
            height: place.size[1],
        };
        Some(self.frames.rect(self.frame_of(row), rect))
    }

    /// Its padding box's top-left on the page.
    pub(crate) fn deferred_padding_origin(&self, node: NodeId) -> Option<[f32; 2]> {
        let (row, place, [x, y]) = self.deferred_place(node)?;
        let origin = [x + place.border[0], y + place.border[1]];
        Some(self.frames.point(self.frame_of(row), origin))
    }

    /// Whether `node` is a deferred row's descendant with a box and is
    /// `visibility: visible`.
    pub(crate) fn deferred_visible(&self, node: NodeId) -> bool {
        self.deferred_place(node)
            .is_some_and(|(_, place, _)| place.visible)
    }

    /// The border box of `node` when the paint holds one of its own:
    /// never answered from a region's or a deferred row's record.
    pub(crate) fn own_border_box(&self, node: NodeId) -> Option<BoxRect> {
        let rect = *self.rects.get(&node)?;
        Some(self.frames.rect(self.frame_of(node), rect))
    }

    /// Whether `node` has a box of its own: [`Self::own_border_box`] is
    /// `Some`, without resolving its frame.
    pub(crate) fn has_own_box(&self, node: NodeId) -> bool {
        self.rects.contains_key(&node)
    }

    /// The descendant's row, its box, and the box's corner in the row's
    /// frame.
    fn deferred_place(&self, node: NodeId) -> Option<(NodeId, Place, [f32; 2])> {
        let mut rows = self.rows.as_ref()?.borrow_mut();
        let row = rows.row_of(node)?;
        let at = *self.rects.get(&row)?;
        let places = rows.places(row, [at.width, at.height])?;
        let index = places.iter().position(|place| place.node == Some(node))?;
        Some((row, places[index], corner_of(&places, index, [at.x, at.y])))
    }
}
