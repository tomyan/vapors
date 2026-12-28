//! The rounded border boxes of region members. A member's hit is kept
//! at its root's paint label (`layout/region_paint.rs`), so that label
//! holds one shape for each rounded member, where any other label holds
//! at most its own element's. Never both: a rounded element roots no
//! region (`layout/region_style.rs` `root_part`). One map holds both
//! kinds, so the hits, which the painted state holds inline and every
//! update moves, are no larger for it (a second map, 32 bytes or 8
//! boxed, cost each of an update's 5 moves about 10 instructions).

use vapors_dom::NodeId;

use super::{KeptHits, Shape};
use crate::paint_labels::Label;

/// The rounded border boxes at one label.
#[derive(Debug, PartialEq)]
pub(super) enum Shapes {
    /// Its own element's.
    Own(Shape),
    /// Its region members', in paint order.
    Members(Vec<Shape>),
}

impl KeptHits {
    /// Notes `shapes`, the rounded border boxes of the region members
    /// whose hits are at `label`. Panics when the label holds its own
    /// element's rounded border box, which roots no region.
    pub(super) fn put_member_shapes(&mut self, label: Label, shapes: &[Shape]) {
        if shapes.is_empty() {
            return;
        }
        let before = self.shaped.insert(label, Shapes::Members(shapes.to_vec()));
        assert!(
            !matches!(before, Some(Shapes::Own(_))),
            "label {label} holds its own rounded border box and region members' shapes: a rounded \
             element roots no region (layout/region_style.rs root_part); reproduce with `cargo xtask test`"
        );
    }

    /// The rounded border box that cuts `node`'s hit at `label`: the
    /// label's own element's, or `node`'s as a region member there;
    /// `None` when the label has none, or `node` is a root or a member
    /// with square corners.
    pub(super) fn shape_of(&self, label: Label, node: NodeId) -> Option<&Shape> {
        match self.shaped.get(&label)? {
            Shapes::Own(shape) => Some(shape),
            Shapes::Members(shapes) => shapes.iter().find(|shape| shape.0 == node),
        }
    }
}
