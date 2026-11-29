//! After layout, a checkbox whose tick is a shape (`checkbox_tick_shape.rs`)
//! and that has no checkbox box any more (`display: none` on it or an
//! ancestor, or its `type` changed) has the shape released: paint never
//! visits it, so it would otherwise hold the shape until it leaves the
//! tree. On a page with no shape tick this is one check of an empty map.

use vapors_dom::NodeId;

use crate::document::Document;
use crate::layout::{Key, Placed};

impl Document {
    /// Releases the shape tick of each checkbox `placed` gives no
    /// checkbox box.
    pub(crate) fn release_unplaced_ticks(&self, placed: &Placed) {
        if self.shapes.borrow().ticks.is_empty() {
            return;
        }
        let ticks: Vec<NodeId> = self.shapes.borrow().ticks.iter().copied().collect();
        for node in ticks {
            if !is_checkbox_box(placed, node) {
                self.shapes.borrow_mut().release(node);
            }
        }
    }
}

/// Whether `placed` gives `node` a box that is a checkbox's.
fn is_checkbox_box(placed: &Placed, node: NodeId) -> bool {
    let slot = placed.slots.of(Key::Element(node));
    slot.and_then(|slot| placed.boxes.get(slot))
        .is_some_and(|layout_box| layout_box.checked.is_some())
}
