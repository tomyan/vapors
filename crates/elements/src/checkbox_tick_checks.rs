//! A checkbox's tick outside paint. After layout, a checkbox whose tick
//! is a shape (`checkbox_tick_shape.rs`) and that has no checkbox box any
//! more (`display: none` on it or an ancestor, or its `type` changed) has
//! the shape released: paint never visits it, so it would otherwise hold
//! the shape until it leaves the tree. On a page with no shape tick this
//! is one check of an empty map. After paint, a tick too large to draw
//! refuses the update, naming the checkbox, as the atlas's refusal of it
//! did before the shape route (df948235).

use vapors_dom::NodeId;

use crate::checkbox_tick_shape::MAX_SIDE_DEVICE_PX;
use crate::document::Document;
use crate::error::ElementError;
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

impl Document {
    /// One refusal per checkbox in `refused`, with its tick's square's
    /// side in device px, which paint did not draw.
    ///
    /// # Errors
    /// Any checkbox in `refused`.
    pub(crate) fn refuse_large_ticks(
        &self,
        refused: &[(NodeId, f32)],
    ) -> Result<(), Vec<ElementError>> {
        if refused.is_empty() {
            return Ok(());
        }
        let mut errors = Vec::new();
        let mut seen: Vec<NodeId> = Vec::new();
        for &(node, side) in refused {
            if seen.contains(&node) {
                continue; // paint can visit a box twice (a debug build's check)
            }
            seen.push(node);
            let element = crate::check::describe(&self.arena, node);
            errors.push(ElementError::Refused(too_large(&element, side)));
        }
        Err(errors)
    }
}

fn too_large(element: &str, side: f32) -> String {
    format!(
        "{element}: its checked tick would be drawn in a square of {side} device px, past the \
         {MAX_SIDE_DEVICE_PX} px a checkbox's tick is drawn at; paint refuses the update rather \
         than draw it; fix: make the checkbox smaller; reproduce: `cargo test -p vapors-elements \
         --test tests checkbox_tick_limit`"
    )
}

/// Whether `placed` gives `node` a box that is a checkbox's.
fn is_checkbox_box(placed: &Placed, node: NodeId) -> bool {
    let slot = placed.slots.of(Key::Element(node));
    slot.and_then(|slot| placed.boxes.get(slot))
        .is_some_and(|layout_box| layout_box.checked.is_some())
}
