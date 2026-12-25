//! What one box's paint is written into before it is kept as its part
//! (`kept_box.rs`): the scene items, the ids they name in the paint's
//! slabs (`slab.rs`), and the box's entries for the pointer and focus.

use vapors_dom::NodeId;
use vapors_scene::Scene;

use crate::layout::BoxRect;
use crate::node_map::{NodeMap, NodeSet};
use crate::style::Cursor;

/// One step's paint, being written.
#[derive(Default)]
pub(crate) struct Painting {
    pub(crate) scene: Scene,
    /// The paint's slabs, lent while a box is painted.
    pub(crate) slabs: crate::slab::Slabs,
    /// The parts of its box that take the pointer, in painting order.
    pub(crate) hits: Vec<(NodeId, BoxRect)>,
    pub(crate) cursors: NodeMap<Cursor>,
    pub(crate) visible: NodeSet,
    /// Its inline elements' border boxes (`paint_inline.rs`).
    pub(crate) rects: NodeMap<BoxRect>,
    pub(crate) ranges: NodeMap<crate::range_paint::Track>,
    pub(crate) text_origins: NodeMap<[f32; 2]>,
    /// The element whose own hit's border box is rounded, and its radii,
    /// fitted, in CSS px, when any is above 0: a point in a cut-off
    /// corner misses it, as Chromium hits a box by its rounded border box.
    pub(crate) own_radii: Option<(NodeId, [f32; 4])>,
    /// The members and runs of a region painted in its root's part
    /// (`layout/region_paint.rs`): boxes `boxes_drawn` does not count.
    pub(crate) members: usize,
}
