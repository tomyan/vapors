//! What a paint answers about the pointer: the box under a point, its
//! cursor, every hit holding the point, and whether a hit's element
//! takes the pointer (`kept_hits.rs` holds the hits).

use vapors_dom::NodeId;

use super::Painted;
use crate::style::Cursor;

impl Painted {
    /// The cursor over `point`: the one of the element it hits, the
    /// default arrow where it hits none. Boxes only, as `hit`: over a
    /// `gpu-surface` with a watched scene this is the surface's cursor,
    /// or, for a surface that does not take the pointer, that of the box
    /// below it; `Document::cursor` gives the mesh's.
    #[must_use]
    pub fn cursor(&self, point: [f32; 2]) -> Cursor {
        self.hit(point)
            .and_then(|node| self.cursors.get(&node).copied())
            .unwrap_or(Cursor::Default)
    }

    /// The topmost element under `point` (CSS pixels) that takes the
    /// pointer: the last one painted whose border box holds it. A box
    /// holds its left and top edges, not its right and bottom. Boxes
    /// only: a watched scene's meshes are hit through `Document::hit`,
    /// and a `gpu-surface` that does not take the pointer is passed
    /// over; scrolling starts here, at the box under the pointer.
    #[must_use]
    pub fn hit(&self, point: [f32; 2]) -> Option<NodeId> {
        let rounding = |slot| self.order.clips.rounding(slot);
        let top = self.kept_hits().hit(point, &self.frames, &rounding)?;
        if self.takes_pointer(top) {
            return Some(top); // one scan, where no surface passes the pointer
        }
        let mut held = self.held(point).into_iter();
        held.find(|node| self.takes_pointer(*node))
    }

    /// The element of every hit holding `point`, the last painted first
    /// (`KeptHits::held`): those that take the pointer, and each visible
    /// `gpu-surface` that does not (`takes_pointer`).
    pub(crate) fn held(&self, point: [f32; 2]) -> Vec<NodeId> {
        let rounding = |slot| self.order.clips.rounding(slot);
        self.kept_hits().held(point, &self.frames, &rounding)
    }

    /// Whether `node`, which has a hit, takes the pointer: every element
    /// that does paints its cursor with its hit (`paint_own.rs`,
    /// `paint_inline.rs`). A hit with no cursor is a `gpu-surface`'s
    /// whose `pointer-events` is `none`: the pointer goes to the mesh its
    /// scene answers there, else to the hit below (`events_hit.rs`).
    pub(crate) fn takes_pointer(&self, node: NodeId) -> bool {
        self.cursors.contains_key(&node)
    }

    /// The kept hits, gathered from the scene view when none are kept.
    pub(crate) fn kept_hits(&self) -> &crate::kept_hits::KeptHits {
        self.hits
            .get_or_init(|| crate::kept_hits::KeptHits::of(&self.scene()))
    }
}
